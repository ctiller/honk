use std::collections::HashSet;
use std::fmt::Write;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

macro_rules! c { ($($t:tt)*) => { $($t)* } }

impl<'a> CodeGen<'a> {
    pub fn open_ib_nrvo(&mut self, ib: NodeId, d: &Dst) -> Option<VarDefId> {
        c! {
            let NodeKind::InlineBlock { sf, spec, body } = self.ast.nodes[ib].kind else { return None; };
            if d.k != DstKind::Stack || self.ast.fnspecs[spec].rets.len() != 1 { return None; }
            let vd = crate::clone::walk::named_result_of(self.ast, body, sf, 1, 0, None)?;
            let ct = self.ast.vardefs[vd].ty?;
            if !self.is_bytes_t(ct) || self.nrvo.contains_key(&vd) { return None; }
            let mut nd = NrvoDest { stk: d.s.clone(), inlined: true, ..Default::default() };
            let arr = |cg: &Self, t: TypeId| match cg.ast.types[t].kind {
                TypeKind::Array { akind, sub, len_storage, .. } => Some((akind, sub, len_storage)),
                _ => None,
            };
            if !self.is_resz(ct) {
                if !d.lenlv.is_empty() || d.t.is_none_or(|dt| !self.t_eq(ct, dt)) { return None; }
                self.nrvo.insert(vd, nd);
                return Some(vd);
            }
            if !d.lenlv.is_empty() {
                let dt = d.t?;
                let (c_sub, d_info) = (arr(self, ct).map(|x| x.1), arr(self, dt));
                let match_elem = |(k, s, _)| (self.is_resz(dt) || k == ArrayKind::Var) && self.t_eq(c_sub.unwrap(), s);
                if !self.t_eq(ct, dt) && !(c_sub.is_some() && d_info.is_some_and(match_elem)) { return None; }
                nd.lenlv = d.lenlv.clone(); nd.fo = self.is_frame_obj(ct);
            } else {
                let mut at = self.ast.fnspecs[spec].rets[0];
                let (_, at_sub, _) = arr(self, at).filter(|x| x.0 == ArrayKind::Var)?;
                if let Some(dt) = d.t {
                    let (_, dt_sub, _) = arr(self, dt).filter(|x| x.0 == ArrayKind::Var)?;
                    if !self.t_eq(dt_sub, at_sub) { return None; }
                    at = dt;
                }
                let (_, cur_sub, ls) = arr(self, at)?;
                if arr(self, ct).is_none_or(|x| !self.t_eq(x.1, cur_sub)) { return None; }
                nd.prefix = true; nd.ls = ls.unwrap_or(IntStorage::Varint);
            }
            self.nrvo.insert(vd, nd);
            Some(vd)
        }
    }

    pub fn alias_target(
        &self,
        d: VarDefId,
        init: NodeId,
        path: &mut Option<NodeId>,
    ) -> Option<VarDefId> {
        *path = None;
        let cache_ref = |cg: &Self, t: TypeId| matches!(cg.ast.types[t].kind, TypeKind::Ref { sub, .. } if cg.is_resz(sub) || cg.is_root(sub));
        let cur = self.curspec?;
        let (d_vd, d_ty) = (&self.ast.vardefs[d], self.ast.vardefs[d].ty?);
        let opt = matches!(
            self.ast.types[d_ty].kind,
            TypeKind::Ref { optional: true, .. }
        );
        let skip = d_vd.is_var || d_vd.is_global || d_vd.reusable != 0 || !cache_ref(self, d_ty);
        if skip || opt || self.pref_var(d) || d_vd.captured || self.capturedvars.contains(&d) {
            return None;
        }
        let fixedref = |cg: &Self, t: VarDefId| -> Option<VarDefId> {
            c! {
                let ty = cg.ast.vardefs[t].ty?;
                if !cache_ref(cg, ty) { return None; }
                if cg.refalias.contains_key(&t) { return Some(t); }
                let v = &cg.ast.vardefs[t];
                let in_p = cg.ast.fnspecs[cur].params.contains(&t) || cg.cur_info().is_some_and(|i| i.freevars.contains(&t));
                let bad = v.is_var || v.is_global || v.reusable != 0 || cg.pref_var(t);
                if in_p && !bad { Some(t) } else { None }
            }
        };
        let d_sub = match self.ast.types[d_ty].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => return None,
        };
        if let (TType::BitAnd, child) = match self.ast.nodes[init].kind {
            NodeKind::Unary { op, expr } => (op, expr),
            _ => (TType::Eof, 0),
        } {
            c! {
                if self.ast.nodes[child].expr_type.is_none_or(|ct| !self.t_eq(d_sub, ct)) { return None; }
                if let NodeKind::Ident { .. } = self.ast.nodes[child].kind {
                    let (t, ty) = (self.ast.nodes[child].vdef?, self.ast.vardefs[self.ast.nodes[child].vdef?].ty?);
                    return if self.ast.vardefs[t].reusable != 0 || (!self.is_resz(ty) && !self.is_root(ty)) { None } else { Some(t) };
                }
                let (mut n, mut comp) = (child, None);
                while let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
                    if !self.ast.nodes[n].is_field() || self.ast.nodes[obj].expr_type.is_none() { return None; }
                    comp = Some(n); n = obj;
                    let is_ref = self.ast.nodes[n].expr_type.is_some_and(|et| matches!(self.ast.types[et].kind, TypeKind::Ref { .. }));
                    if !matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) && is_ref { return None; }
                }
                let t = match self.ast.nodes[n].kind { NodeKind::Ident { .. } => self.ast.nodes[n].vdef, _ => None }?;
                if n == child { return None; }
                let (mut t_id, mut ty) = (t, self.ast.vardefs[t].ty?);
                if let Some(c) = comp && self.is_root(ty) {
                    let fi = self.ast.nodes[c].field_idx;
                    if fi >= 0 && (fi as usize) < self.ast.vardefs[t_id].components.len() {
                        t_id = self.ast.vardefs[t_id].components[fi as usize]; ty = self.ast.vardefs[t_id].ty?;
                    } else { return None; }
                }
                let bad = if self.is_resz(ty) { self.ast.vardefs[t_id].reusable != 0 } else { fixedref(self, t_id).is_none() };
                if bad { return None; }
                *path = Some(child);
                return Some(t_id);
            }
        }
        c! {
            let t = match self.ast.nodes[init].kind { NodeKind::Ident { .. } => self.ast.nodes[init].vdef, _ => None }?;
            let (ty, init_et) = (self.ast.vardefs[t].ty?, self.ast.nodes[init].expr_type?);
            if !self.t_eq(init_et, d_ty) { return None; }
            if (self.is_resz(ty) || self.is_root(ty)) && self.ast.vardefs[t].reusable == 0 && self.t_eq(d_sub, ty) { return Some(t); }
            if !self.t_eq(ty, d_ty) { return None; }
            if let Some(&target) = self.refalias.get(&t) {
                *path = self.aliaspath.get(&t).copied();
                return Some(target);
            }
            fixedref(self, t)
        }
    }

    pub fn handed_ref(&self, n: NodeId) -> bool {
        match self.ast.nodes[n].kind {
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => self
                .field_chain_root(expr, false)
                .is_some_and(|r| matches!(self.ast.nodes[r].kind, NodeKind::Ident { .. })),
            _ => false,
        }
    }

    pub fn field_chain_root(&self, mut n: NodeId, typed: bool) -> Option<NodeId> {
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
            if !self.ast.nodes[n].is_field() || (typed && self.ast.nodes[obj].expr_type.is_none()) {
                return None;
            }
            n = obj;
            let is_ref = self.ast.nodes[n]
                .expr_type
                .is_some_and(|et| matches!(self.ast.types[et].kind, TypeKind::Ref { .. }));
            if !matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) && is_ref {
                return None;
            }
        }
        Some(n)
    }

    pub fn find_ref_aliases(&mut self, sp: FnSpecId) {
        for &p in &self.ast.fnspecs[sp].params {
            if let Some(&t) = self.knownrootparams.get(&p) {
                self.refalias.insert(p, t);
            }
        }
        let Some(body) = self.ast.fnspecs[sp].body else {
            return;
        };
        let mut stack = vec![body];
        while let Some(n) = stack.pop() {
            let pairs: Option<(Vec<VarDefId>, Vec<NodeId>)> = match &self.ast.nodes[n].kind {
                NodeKind::VarDecl { inits, .. } if self.ast.nodes[n].defs.len() == inits.len() => {
                    Some((self.ast.nodes[n].defs.clone(), inits.clone()))
                }
                NodeKind::Call { args, .. } => self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .filter(|ci| ci.fv_body.is_some())
                    .map(|ci| (ci.fv_params.clone(), args.clone())),
                _ => None,
            };
            if let Some((defs, inits)) = pairs {
                for (&d, &init) in defs.iter().zip(inits.iter()) {
                    let mut p = None;
                    if let Some(t) = self.alias_target(d, init, &mut p) {
                        self.refalias.insert(d, t);
                        if let Some(path) = p {
                            self.aliaspath.insert(d, path);
                        }
                    }
                }
            }
            crate::clone::walk::run_children(self.ast, n, |ch| stack.push(ch));
        }
    }

    pub fn plan_top_classes(&mut self, sp: FnSpecId) {
        c! { self.topown = false; self.topglob = false; self.topcap = false; self.topdst = false; self.reftops = false; }
        let fvs = self
            .sinfo
            .get(&sp)
            .map(|i| i.freevars.clone())
            .unwrap_or_default();
        let carries = |cg: &Self, v: VarDefId| {
            cg.pref_var(v) || cg.ast.vardefs[v].ty.is_some_and(|t| matches!(cg.ast.types[t].kind, TypeKind::Ref { sub, .. } if cg.is_resz(sub) || cg.is_root(sub)))
        };
        let (mut fatparam, mut fatfv, mut capresz, mut globals, mut unknown) =
            (false, false, false, false, false);
        for (i, &p) in self.ast.fnspecs[sp].params.iter().enumerate() {
            if self.knownrootparams.contains_key(&p) {
                globals = true;
            } else if carries(self, p) || self.is_pool_param(sp, i) {
                fatparam = true;
            }
        }
        for &fv in &fvs {
            let v = &self.ast.vardefs[fv];
            if v.reusable != 0 || carries(self, fv) {
                fatfv = true;
            } else if v.ty.is_some_and(|t| self.is_resz(t) || self.is_root(t)) {
                capresz = true;
            }
        }
        let (mut localexits, mut returns) = (HashSet::from([self.ast.fnspecs[sp].sf]), Vec::new());
        if let Some(body) = self.ast.fnspecs[sp].body {
            let mut stack = vec![body];
            while let Some(n) = stack.pop() {
                c! {
                    if let NodeKind::InlineBlock { sf, .. } = self.ast.nodes[n].kind { localexits.insert(sf); }
                    if let NodeKind::Return { .. } = self.ast.nodes[n].kind && let Some(t) = self.ast.nodes[n].target { returns.push(t); }
                    let is_root_ref = |et: TypeId| matches!(self.ast.types[et].kind, TypeKind::Ref { sub, .. } if self.is_root(sub));
                    if let Some(et) = self.ast.nodes[n].expr_type && (self.is_fat_ref(et) || is_root_ref(et))
                        && !matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) && !self.handed_ref(n) { unknown = true; }
                    if let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind && self.ast.nodes[obj].expr_type.is_some_and(is_root_ref) && !matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
                        unknown = true;
                    }
                    crate::clone::walk::node_vars(self.ast, n, |v| {
                        if carries(self, v) && !self.refalias.contains_key(&v) && !self.ast.fnspecs[sp].params.contains(&v) && !fvs.contains(&v) { unknown = true; }
                        let vd = &self.ast.vardefs[v];
                        if vd.is_global && vd.ty.is_some_and(|t| self.is_bytes_t(t) || self.holds_fat_ref(t)) { globals = true; }
                    });
                    crate::clone::walk::run_children(self.ast, n, |ch| stack.push(ch));
                }
            }
        }
        let (farreturn, nonfixedret) = (
            returns.iter().any(|t| !localexits.contains(t)),
            self.ast.fnspecs[sp]
                .rets
                .iter()
                .any(|&rt| self.is_bytes_t(rt)),
        );
        c! {
            self.topown = !unknown;
            self.topglob = self.topown && !fatparam && !fatfv;
            self.topcap = self.topglob && capresz && !farreturn;
            self.topdst = self.topglob && !capresz && !globals && nonfixedret && !farreturn && !self.fromids.contains_key(&sp);
            self.reftops = !self.topglob && self.ref_tops_ok(sp, farreturn);
            self.cachetops = self.topown || self.reftops;
        }
    }

    pub fn ref_tops_ok(&self, sp: FnSpecId, farreturn: bool) -> bool {
        let rootref = |cg: &Self, t: TypeId| matches!(cg.ast.types[t].kind, TypeKind::Ref { sub, .. } if cg.is_root(sub));
        let (mut hasroots, mut hasfat) = (false, false);
        for &pt in &self.ast.fnspecs[sp].arg_types {
            c! { hasroots |= rootref(self, pt); hasfat |= self.is_fat_ref(pt); }
        }
        let bad_fv = self.sinfo.get(&sp).is_some_and(|info| {
            info.freevars.iter().any(|&fv| {
                self.ast.vardefs[fv]
                    .ty
                    .is_some_and(|t| self.is_root(t) || rootref(self, t))
            })
        });
        if (hasroots && hasfat) || bad_fv {
            return false;
        }
        let (mut fatparams, mut classes, mut pointees, mut concrete) =
            (HashSet::new(), HashSet::new(), Vec::new(), true);
        for (i, &p) in self.ast.fnspecs[sp].params.iter().enumerate() {
            c! {
                let pt = self.ast.fnspecs[sp].arg_types[i];
                if !self.is_fat_ref(pt) && !rootref(self, pt) { continue; }
                let vd = &self.ast.vardefs[p];
                let root = vd.ref_prov.root(&self.ast.vardefs);
                let bad_root = !vd.ref_root_known || root.is_none() || !vd.ref_prov.exact() || !classes.insert(root.unwrap());
                if (rootref(self, pt) && vd.is_var) || bad_root { return false; }
                fatparams.insert(p);
                let sub = match self.ast.types[pt].kind { TypeKind::Ref { sub, .. } => sub, _ => unreachable!() };
                if rootref(self, pt) {
                    let si = self.si(sub);
                    for ft in self.ast.structinsts[si].ftypes.iter().copied().flatten() {
                        if self.is_resz(ft) { pointees.push(ft); }
                    }
                } else { pointees.push(sub); }
                concrete &= i < self.ast.fnspecs[sp].roots.len() && self.ast.fnspecs[sp].roots[i].concrete;
            }
        }
        let sp_spec = &self.ast.fnspecs[sp];
        let has_resz = sp_spec.arg_types.iter().any(|&pt| self.is_resz(pt));
        let has_ret_bytes = sp_spec.rets.iter().any(|&rt| self.is_bytes_t(rt));
        let bad_fv2 = self.sinfo.get(&sp).is_some_and(|i| {
            i.freevars.iter().any(|&fv| {
                let vd = &self.ast.vardefs[fv];
                vd.reusable != 0 || vd.ty.is_some_and(|t| self.is_resz(t) || self.is_fat_ref(t))
            })
        });
        if fatparams.is_empty()
            || (fatparams.len() > 1 && !concrete)
            || has_resz
            || has_ret_bytes
            || self.fromids.contains_key(&sp)
            || farreturn
            || bad_fv2
        {
            return false;
        }
        let maybeparam = |cg: &Self, mut gt: TypeId| -> bool {
            while !pointees.iter().any(|&pt| cg.t_eq(pt, gt)) {
                if !cg.is_frame_obj(gt) {
                    return false;
                }
                let si = &cg.ast.structinsts[cg.si(gt)];
                let last =
                    last_real_field(&cg.ast.structs[si.st].fields).expect("frame obj fields");
                gt = si.ftypes[last].expect("frame obj field type");
            }
            true
        };
        let mut ok = true;
        if let Some(body) = self.ast.fnspecs[sp].body {
            let mut stack = vec![body];
            while let Some(n) = stack.pop() {
                c! {
                    if !ok { return false; }
                    if let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind && self.ast.nodes[obj].expr_type.is_some_and(|et| rootref(self, et)) && !matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
                        return false;
                    }
                    if let Some(et) = self.ast.nodes[n].expr_type && (self.is_fat_ref(et) || rootref(self, et)) {
                        let id_v = match self.ast.nodes[n].kind { NodeKind::Ident { .. } => self.ast.nodes[n].vdef, _ => None };
                        let ok_id = id_v.is_some_and(|v| fatparams.contains(&v) || self.refalias.contains_key(&v));
                        if !self.handed_ref(n) && !ok_id { return false; }
                    }
                    crate::clone::walk::node_vars(self.ast, n, |v| {
                        let Some(ty) = self.ast.vardefs[v].ty else { return };
                        if (self.is_fat_ref(ty) || rootref(self, ty)) && !fatparams.contains(&v) && !self.refalias.contains_key(&v) { ok = false; }
                        let any_comp = |v: &VarDef| v.components.iter().any(|&c| self.ast.vardefs[c].ty.is_some_and(|ct| self.is_bytes_t(ct) && maybeparam(self, ct)));
                        let vd = &self.ast.vardefs[v];
                        if vd.is_global && ((self.is_bytes_t(ty) && maybeparam(self, ty)) || (self.is_root(ty) && any_comp(vd))) { ok = false; }
                    });
                    crate::clone::walk::run_children(self.ast, n, |ch| stack.push(ch));
                }
            }
        }
        ok
    }

    pub fn reset_fn_state(&mut self) {
        c! {
            self.toporder.clear(); self.lenslots.clear(); self.growth.clear(); self.loopparent.clear();
            self.loopcons.clear(); self.loopstack.clear(); self.refstkexprs.clear(); self.capstkexprs.clear();
            self.vnames.clear(); self.refalias.clear(); self.aliaspath.clear(); self.aliasbound.clear();
            self.views.clear(); self.fieldviews.clear(); self.vstk.clear(); self.vpool.clear();
            self.poolbases.clear(); self.fvptr.clear(); self.fnused.clear(); self.fnnextsuffix.clear();
            self.nrvo.clear(); self.fdstsaves.clear(); self.openat.clear(); self.dsttop0.clear();
            self.cscopes.clear(); self.body.clear();
            self.markers = false; self.cachetops = false; self.reftops = false; self.topown = false;
            self.topglob = false; self.topcap = false; self.topdst = false; self.termjump = false;
            self.tmpn = 0; self.stknext = 0; self.stkmax = 0; self.ind = 1;
        }
    }

    pub fn ensure_er(&mut self, sp: FnSpecId) -> String {
        c! {
            if let Some(name) = self.ernames.get(&sp) { return name.clone(); }
            let rets = self.ast.fnspecs[sp].rets.clone();
            let has_body = self.ast.fnspecs[sp].body.is_some();
            let is_var_arr = |t: TypeId| matches!(self.ast.types[t].kind, TypeKind::Array { akind, .. } if akind == ArrayKind::Var);
            let ok = rets.len() == 1 && is_var_arr(rets[0]) && has_body && !self.fromids.contains_key(&sp);
            if !ok { self.ernames.insert(sp, String::new()); return String::new(); }
            let name = self.unique(format!("{}_er", self.sinfo[&sp].cname));
            self.ernames.insert(sp, name.clone());
            let (ret, params, attrs) = (self.sig_ret(sp), self.sig_params(sp, false, true), Self::fn_attrs(&self.ast.fnspecs[sp]));
            let _ = writeln!(self.protos, "static {attrs}{ret} {name}({params});");
            self.erqueue.push(sp);
            name
        }
    }

    pub fn brace_fields(&self, ct: &str) -> Vec<String> {
        match ct {
            "gs_rref" => vec!["hdr".into(), "stk".into()],
            "gs_rhdr" => vec!["base".into(), "len".into()],
            _ if self.slicects.contains(ct) => vec!["data".into(), "len".into()],
            _ => Vec::new(),
        }
    }

    pub fn split_brace_init(init: &str) -> Vec<String> {
        c! {
            let s = init.trim();
            if s.len() < 2 || !s.starts_with('{') || !s.ends_with('}') { return Vec::new(); }
            let (body, bytes) = (&s[1..s.len() - 1], &s.as_bytes()[1..s.len() - 1]);
            let (mut parts, mut depth, mut start, mut i) = (Vec::new(), 0i32, 0, 0);
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'"' || c == b'\'' {
                    i += 1;
                    while i < bytes.len() && bytes[i] != c {
                        if bytes[i] == b'\\' { i += 1; }
                        i += 1;
                    }
                } else if c == b'(' || c == b'[' || c == b'{' { depth += 1; }
                else if c == b')' || c == b']' || c == b'}' { depth -= 1; }
                else if c == b',' && depth == 0 {
                    parts.push(body[start..i].trim().to_string()); start = i + 1;
                }
                i += 1;
            }
            parts.push(body[start..].trim().to_string());
            if parts.iter().any(|p| p.is_empty()) { Vec::new() } else { parts }
        }
    }

    pub fn hoist_aggregate_decls(&self, b: &mut String) -> String {
        c! {
            const KEEP: &str = "int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t float double int char size_t void return goto break continue else do case default static const extern volatile register unsigned signed long short struct union enum typedef if for while switch";
            let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let (mut decls, mut out) = (String::new(), String::with_capacity(b.len()));
            for line in b.lines() {
                let trimmed = line.trim_start_matches(' ');
                let (indent, ty_end) = (line.len() - trimmed.len(), trimmed.find(|c| !is_id(c)).unwrap_or(trimmed.len()));
                let (ty, mut hoist, mut name, mut init) = (&trimmed[..ty_end], false, "", "");
                if !ty.is_empty() && !ty.starts_with(|c: char| c.is_ascii_digit()) && !KEEP.split_whitespace().any(|k| k == ty) && trimmed[ty_end..].starts_with(' ') {
                    let after = &trimmed[ty_end + 1..];
                    let n_end = after.find(|c| !is_id(c)).unwrap_or(after.len());
                    let n = &after[..n_end];
                    if !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) {
                        let rest = &after[n_end..];
                        if rest == ";" { name = n; hoist = true; }
                        else if rest.starts_with(" = ") && rest.ends_with(';') {
                            name = n; init = &rest[3..rest.len() - 1]; hoist = true;
                        }
                    }
                }
                if !hoist { out.push_str(line); out.push('\n'); continue; }
                let _ = writeln!(decls, "    {ty} {name};");
                if !init.is_empty() {
                    out.extend(std::iter::repeat_n(' ', indent));
                    let fs = self.brace_fields(ty);
                    let vals = if !init.starts_with('{') || fs.is_empty() { Vec::new() } else { Self::split_brace_init(init) };
                    if !init.starts_with('{') { let _ = writeln!(out, "{name} = {init};"); }
                    else if fs.is_empty() || vals.len() != fs.len() { let _ = writeln!(out, "{name} = ({ty}){init};"); }
                    else {
                        let inits: Vec<_> = fs.iter().zip(vals.iter()).map(|(f, v)| format!("{name}.{f} = {v};")).collect();
                        let _ = writeln!(out, "{}", inits.join(" "));
                    }
                }
            }
            *b = out;
            decls
        }
    }

    pub fn emit_simd_versions(&mut self, sp: FnSpecId, name: &str, params: &str, fnbody: &str) {
        c! {
            let mut args = Vec::new();
            if params != "void" {
                for part in params.split(',') {
                    let p = part.trim();
                    let nb = p.as_bytes().iter().rposition(|&c| !c.is_ascii_alphanumeric() && c != b'_').map_or(0, |x| x + 1);
                    args.push(&p[nb..]);
                }
            }
            let (args, ret) = (args.join(", "), self.sig_ret(sp));
            let mut versions = vec![String::new(); (SIMD_LEVELS + 1) as usize];
            for lv in (1..=SIMD_LEVELS).rev() {
                let vname = self.unique(format!("{name}_simd{lv}"));
                versions[lv as usize] = vname.clone();
                let _ = write!(self.code, "#if GS_SIMD >= {lv}\n#undef GS_MUL_ADD_MODE\n#define GS_MUL_ADD_MODE fused\nGS_SIMD_TARGET{lv} static {ret} {vname}({params}) {{\n{fnbody}}}\n#undef GS_MUL_ADD_MODE\n#define GS_MUL_ADD_MODE GS_MUL_ADD_BASE\n#endif\n");
            }
            let _ = write!(self.code, "static {ret} {name}({params}) {{\n#if GS_SIMD >= 1\n    switch (gs_simd_level()) {{\n");
            for lv in (1..=SIMD_LEVELS).rev() {
                if lv > 1 { let _ = writeln!(self.code, "#if GS_SIMD >= {lv}"); }
                let call = format!("{}({args})", versions[lv as usize]);
                let ret_stmt = if ret == "void" { format!("{call}; return;") } else { format!("return {call};") };
                let _ = writeln!(self.code, "    case {lv}: {ret_stmt}");
                if lv > 1 { let _ = writeln!(self.code, "#endif"); }
            }
            let _ = write!(self.code, "    }}\n#endif\n{fnbody}}}\n\n");
        }
    }

    pub fn emit_spec(&mut self, sp: FnSpecId, er: bool) {
        c! {
            self.curspec = Some(sp); self.emiter = er; self.reset_fn_state();
            let needs_sp = self.sinfo.get(&sp).is_some_and(|info| info.needssp);
            self.spexpr = if needs_sp { "gs_sp" } else { "0" }.to_string();
            self.find_ref_aliases(sp); self.plan_top_classes(sp);
            self.markers = true; self.push_sc(SC_FN);
        }
        let params = self.sig_params(sp, true, er);
        if self.reftops {
            let arg_types = self.ast.fnspecs[sp].arg_types.clone();
            let sp_params = self.ast.fnspecs[sp].params.clone();
            for (i, &pt) in arg_types.iter().enumerate() {
                if let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind
                    && self.is_root(sub)
                {
                    c! {
                        let mut owner = self.var_loc(sp_params[i]);
                        self.deref_loc(&mut owner); let si = self.si(owner.t.expect("owner.t"));
                        let ftypes = self.ast.structinsts[si].ftypes.clone();
                        for (f, ft) in ftypes.into_iter().flatten().enumerate() {
                            if self.is_resz(ft) {
                                let fl = self.field_loc_at(owner.clone(), f);
                                self.refstkexprs.insert(fl.stk);
                            }
                        }
                    }
                    continue;
                }
                if self.is_fat_ref(pt) {
                    c! {
                        let pn = self.local_name(sp_params[i]);
                        self.refstkexprs.insert(format!("{pn}.stk"));
                        if self.is_pool_param(sp, i) { self.refstkexprs.insert(format!("{pn}.flstk")); }
                    }
                }
            }
        }
        if self.topcap {
            let fvs = self
                .sinfo
                .get(&sp)
                .map(|i| i.freevars.clone())
                .unwrap_or_default();
            for fv in fvs {
                c! {
                    let v = &self.ast.vardefs[fv];
                    if v.ty.is_some_and(|t| self.is_resz(t)) && v.reusable == 0
                        && let Some(stk) = self.vstk.get(&fv).cloned() { self.capstkexprs.insert(stk); }
                }
            }
        }
        if !er {
            self.detect_nrvo(sp);
        }
        if let Some(&tid) = self.fromids.get(&sp) {
            self.ensure_from_channels(sp);
            for (i, &rt) in self.ast.fnspecs[sp].rets.clone().iter().enumerate() {
                c! {
                    if self.needs_result_location(rt) {
                        let (sav, chan, rt_ct) = (self.t(), format!("gs_lret_{tid}_{i}"), self.ct(rt, false));
                        self.l(format!("{rt_ct} *{sav} = {chan};\n{chan} = gs_r{i};"));
                        self.fdstsaves.push(format!("{chan} = {sav};"));
                    } else if self.is_bytes_t(rt) {
                        let sav = self.t();
                        self.l(format!("gs_stack *{sav} = gs_fdst_{tid}_{i};\ngs_fdst_{tid}_{i} = gs_dst{i};"));
                        self.fdstsaves.push(format!("gs_fdst_{tid}_{i} = {sav};"));
                    }
                }
            }
        }
        let body_node = self.ast.fnspecs[sp].body.expect("fn spec body");
        let (stmts, tail) = match &self.ast.nodes[body_node].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (Vec::new(), Some(body_node)),
        };
        for st in stmts {
            self.gen_stmt(st);
        }
        if let Some(tail) = tail {
            let is_if_no_else = matches!(
                self.ast.nodes[tail].kind,
                NodeKind::IfExpr { else_b: None, .. }
            );
            let asval = !self.ast.fnspecs[sp].rets.is_empty()
                && !is_if_no_else
                && !self.is_void_t(self.ast.nodes[tail].expr_type);
            if asval {
                self.gen_normal_return(&[tail]);
            } else {
                self.gen_stmt(tail);
            }
        }
        if !self.termjump {
            let cret = self.sinfo.get(&sp).map_or(-1, |i| i.cret);
            if cret >= 0 {
                let loc = self.loc_args(self.ast.functions[self.ast.fnspecs[sp].sf].line);
                let (d, ct) = (
                    self.t(),
                    self.ct(self.ast.fnspecs[sp].rets[cret as usize], false),
                );
                self.l(format!(
                    "GS_UNREACHABLE({loc});\n{ct} {d} = {{0}};\nreturn {d};"
                ));
            } else {
                self.epilogue("");
            }
        }
        self.cscopes.clear();
        if self.stkmax > 0 && !needs_sp {
            let (line, cname) = (
                self.ast.functions[self.ast.fnspecs[sp].sf].line,
                self.sinfo[&sp].cname.clone(),
            );
            self.fail(
                line,
                format!("internal: {cname} uses data stacks without gs_sp"),
            );
        }
        let cur_own = self.stackown.entry(Some(sp)).or_default();
        *cur_own = (*cur_own).max(self.stkmax);
        let mut plan = self.plan_top_caches();
        let body_copy = self.body.clone();
        let mut bodyout = self.expand_top_markers(&body_copy, &mut plan);
        assert!(!bodyout.contains("@@gs"));
        let decls = self.hoist_aggregate_decls(&mut bodyout);
        let mut fnbody = format!("{}{}", self.paramcopies, decls);
        for (i, top_expr) in self.toporder.iter().enumerate() {
            if let Some(local) = plan.fnlocals.get(i).filter(|l| !l.is_empty()) {
                let _ = writeln!(fnbody, "    uint8_t *{local} = {top_expr}->top;");
            }
        }
        fnbody.push_str(&plan.fnlens);
        for (vd, base_name) in self.poolbases.clone() {
            let _ = writeln!(
                fnbody,
                "    uint8_t *{base_name} = {}.base;",
                self.gnames[&vd]
            );
        }
        fnbody.push_str(&bodyout);
        let name = if er {
            self.ernames[&sp].clone()
        } else {
            self.sinfo[&sp].cname.clone()
        };
        let sf = self.ast.fnspecs[sp].sf;
        if self.ast.functions[sf].is_simd {
            self.emit_simd_versions(sp, &name, &params, &fnbody);
        } else {
            let (attrs, ret) = (Self::fn_attrs(&self.ast.fnspecs[sp]), self.sig_ret(sp));
            let _ = write!(
                self.code,
                "static {attrs}{ret} {name}({params}) {{\n{fnbody}}}\n\n"
            );
        }
        self.curspec = None;
        self.emiter = false;
        self.markers = false;
    }

    pub(crate) fn is_null(&self, n: NodeId) -> bool {
        matches!(self.ast.nodes[n].kind, NodeKind::NullLit)
    }
    pub(crate) fn is_ref_t(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
    }
    pub(crate) fn is_flt_t(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::PrimFloat { .. })
    }
    pub(crate) fn is_lim_t(&self, t: TypeId) -> bool {
        self.ast.types[t].is_array_kind(ArrayKind::Limited)
    }
    pub(crate) fn is_u64(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::PrimInt(IntStorage::U64)))
    }
    pub(crate) fn is_f32_t(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::PrimFloat { is_f32: true }))
    }
    pub(crate) fn is_aggr_t(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| {
            matches!(
                self.ast.types[t].kind,
                TypeKind::Array { .. } | TypeKind::Struct { .. }
            )
        })
    }
    pub(crate) fn ref_len_stg(&self, t: TypeId) -> i32 {
        match self.ast.types[t].kind {
            TypeKind::Ref { len_storage, .. } => len_storage.map_or(-1, |s| s as i32),
            _ => -1,
        }
    }
    pub(crate) fn is_resz_ref(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. } if self.is_resz(sub))
    }
    pub(crate) fn int_stg(&self, t: TypeId) -> IntStorage {
        match self.ast.types[t].kind {
            TypeKind::PrimInt(s) => s,
            _ => IntStorage::I64,
        }
    }
    pub(crate) fn deref_if_ref(&mut self, loc: &mut Loc) {
        if self.is_ref_t(loc.t.unwrap()) {
            self.deref_loc(loc);
        }
    }
}
