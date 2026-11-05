use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use crate::ast::*;
use crate::codegen::state::*;
use crate::token::TType;

type Callee = Option<FnSpecId>;
type Root = (Option<VarDefId>, bool);
type RootMap = HashMap<VarDefId, Root>;
type VMap = HashMap<VarDefId, VarDefId>;
type NSet = HashSet<NodeId>;

fn is_root_st(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Struct { st, .. } if ast.structs[st].is_root)
}
fn is_ref(a: &Ast, t: Option<TypeId>) -> bool {
    t.is_some_and(|t| matches!(a.types[t].kind, TypeKind::Ref { .. }))
}
fn is_sf(cg: &CodeGen, t: TypeId) -> bool {
    cg.is_fix(t) && !cg.is_large_fixed(t) && !cg.needs_result_location(t)
}
fn has_stk(cg: &CodeGen, s: &FnSpec) -> bool {
    s.arg_types.iter().any(|&t| cg.needs_stack(t)) || s.rets.iter().any(|&t| cg.needs_stack(t))
}
fn is_fat(cg: &CodeGen, d: &VarDef) -> bool {
    let Some(t) = d.ty.filter(|_| d.is_global) else {
        return false;
    };
    cg.is_bytes_t(t) || cg.holds_fat_ref(t)
}
fn fat_glob(cg: &CodeGen, d: VarDefId) -> bool {
    cg.ast.vardefs[d].ty.is_some_and(|t| cg.holds_fat_ref(t))
}
fn sbind(
    cg: &CodeGen,
    c: &BTreeSet<VarDefId>,
    sf: &mut VMap,
    h: &mut NSet,
    x: VarDefId,
    y: NodeId,
) {
    if is_split_cand(cg.ast, c, x)
        && cg.ast.vardefs[x]
            .ty
            .zip(cg.ast.nodes[y].expr_type)
            .is_some_and(|(xt, yt)| cg.t_eq(xt, yt))
        && let Some(p) = grp(cg.ast, sf, y)
    {
        sf.insert(x, p);
        h.insert(y);
    }
}
macro_rules! cond {
    ($c:expr, $t:expr, $e:expr) => {
        if $c { $t } else { $e }
    };
}

fn admit_root(ast: &Ast, cap: &BTreeSet<VarDefId>, r: &mut RootMap, v: VarDefId, op: bool) -> bool {
    let d = &ast.vardefs[v];
    let ok = matches!(d.ty.map(|t| &ast.types[t].kind),
        Some(TypeKind::Ref { sub, optional: false, .. }) if is_root_st(ast, *sub));
    if ok {
        let bad = op || d.is_var || d.is_global || d.captured || cap.contains(&v);
        r.entry(v).or_default().1 |= bad;
    }
    ok
}
fn is_split_cand(ast: &Ast, cap: &BTreeSet<VarDefId>, v: VarDefId) -> bool {
    let d = &ast.vardefs[v];
    matches!(d.ty.map(|t| &ast.types[t].kind),
        Some(TypeKind::Ref { sub, optional: false, .. }) if is_root_st(ast, *sub))
        && !d.is_var
        && !d.is_global
        && !d.captured
        && !cap.contains(&v)
}
fn walk_ast(ast: &Ast, root: Option<NodeId>, mut f: impl FnMut(NodeId)) {
    let mut stk = root.into_iter().collect::<Vec<_>>();
    while let Some(n) = stk.pop() {
        f(n);
        crate::clone::walk::run_children(ast, n, |c| stk.push(c));
    }
}
fn walk_specs(ast: &Ast, specs: &[FnSpecId], mut f: impl FnMut(Option<FnSpecId>, NodeId)) {
    for &sp in specs {
        walk_ast(ast, ast.fnspecs[sp].body, |n| f(Some(sp), n));
    }
    for &g in &ast.globals {
        walk_ast(ast, Some(g), |n| f(None, n));
    }
}
fn ident_vdef(ast: &Ast, n: NodeId) -> Option<VarDefId> {
    match ast.nodes[n].kind {
        NodeKind::Ident { .. } => ast.nodes[n].vdef,
        _ => None,
    }
}
fn strip_bitand(ast: &Ast, n: NodeId) -> NodeId {
    match ast.nodes[n].kind {
        NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } => expr,
        _ => n,
    }
}
fn root_value(ast: &Ast, r: &RootMap, arg: Option<NodeId>) -> Root {
    let v = arg.and_then(|n| ident_vdef(ast, strip_bitand(ast, n)));
    let Some(v) = v else { return (None, true) };
    let d = &ast.vardefs[v];
    cond!(
        d.is_global && d.ty.is_some_and(|t| is_root_st(ast, t)),
        (Some(v), false),
        r.get(&v).copied().unwrap_or((None, true))
    )
}
fn ci_callees(ci: &CallInfo) -> impl Iterator<Item = FnSpecId> + '_ {
    let base = ci.spec.into_iter().chain(ci.dispatch.iter().copied());
    base.chain(ci.fmt_specs.iter().map(|&(_, k)| k))
}
fn grp(ast: &Ast, sf: &HashMap<VarDefId, VarDefId>, x: NodeId) -> Option<VarDefId> {
    ident_vdef(ast, x).and_then(|v| sf.get(&v).copied())
}
fn fv_remap(ast: &Ast, n: Option<NodeId>, fv: VarDefId) -> VarDefId {
    let ci = n.and_then(|c| ast.nodes[c].call_info.as_ref());
    ci.and_then(|ci| ci.fv_remap.iter().find(|p| p.0 == fv))
        .map_or(fv, |p| p.1)
}

impl<'a> CodeGen<'a> {
    pub fn is_pool_param(&self, sp: FnSpecId, i: usize) -> bool {
        let spec = &self.ast.fnspecs[sp];
        spec.roots.get(i).is_some_and(|r| r.reusable != 0)
            && self.ast.types[spec.arg_types[i]].carries_pool(&self.ast.types)
    }

    pub fn handed_stacks(&mut self, n: NodeId) -> String {
        let (mut c, mut comp) = (strip_bitand(self.ast, n), None);
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[c].kind {
            if !self.ast.nodes[c].is_field() {
                return String::new();
            }
            comp = Some(c);
            c = obj;
            if !matches!(self.ast.nodes[c].kind, NodeKind::Ident { .. })
                && is_ref(self.ast, self.ast.nodes[c].expr_type)
            {
                return String::new();
            }
        }
        let mut v = ident_vdef(self.ast, c);
        if let (Some(cur), Some(cp)) = (v, comp) {
            let (vd, fi) = (&self.ast.vardefs[cur], self.ast.nodes[cp].field_idx);
            if fi >= 0 && vd.ty.is_some_and(|t| self.is_root(t)) {
                v = vd.components.get(fi as usize).copied();
            }
        }
        while let Some(&tg) = v.and_then(|cur| self.refalias.get(&cur)) {
            v = Some(tg);
        }
        let Some((v, vt)) = v.and_then(|v| self.ast.vardefs[v].ty.map(|t| (v, t))) else {
            return String::new();
        };
        let vd = &self.ast.vardefs[v];
        if (!vd.is_global && !self.vnames.contains_key(&v))
            || (!self.is_resz(vt) && (!self.is_fat_ref(vt) || vd.is_var))
        {
            return String::new();
        }
        let mut lv = self.var_loc(v);
        if lv.t.is_some_and(|t| is_ref(self.ast, Some(t))) {
            self.deref_loc(&mut lv);
        }
        cond!(
            lv.stk.is_empty(),
            String::new(),
            format!("{}\x01{}\x01", lv.stk, lv.flstk)
        )
    }

    pub fn sync_reach(&mut self, callee: Callee, args: &[String], an: &[NodeId]) -> String {
        let Some(callee) = callee else {
            return "*".into();
        };
        let ki = &self.sinfo[&callee];
        let d_fat = |&d: &VarDefId| self.ast.vardefs[d].reusable != 0 || fat_glob(self, d);
        if !self.cachetops || ki.readsalltops || ki.freevars.iter().any(d_fat) {
            return "*".into();
        }
        let mut s = String::new();
        for (i, &pt) in self.ast.fnspecs[callee]
            .arg_types
            .clone()
            .iter()
            .enumerate()
        {
            if !self.is_pool_param(callee, i) && !self.holds_fat_ref(pt) {
                continue;
            }
            let is_plain = matches!(self.ast.types[pt].kind, TypeKind::Ref { sub, .. } if !self.holds_fat_ref(sub));
            if i >= an.len() || !is_plain {
                return "*".into();
            }
            let st = self.handed_stacks(an[i]);
            if st.is_empty() {
                return "*".into();
            }
            s.push_str(&st);
        }
        let ki = &self.sinfo[&callee];
        let bad_rf = (self.reftops || self.topdst || self.topcap) && ki.hasrf;
        let bad_gl = (self.reftops || self.topdst) && !ki.globals.is_empty();
        if bad_rf || bad_gl || ki.globals.iter().any(|&d| fat_glob(self, d)) {
            return "*".into();
        }
        for a in args {
            let _ = write!(s, "{a}\x01");
        }
        for &d in &ki.globals {
            let _ = self.gstks.get(&d).map(|stk| write!(s, "{stk}\x01"));
            let _ = self.gpools.get(&d).map(|p| write!(s, "{}\x01", p.1));
        }
        s
    }

    pub fn find_known_root_params(&mut self) {
        let (ast, cap) = (&self.ast, &self.capturedvars);
        let (mut changed, mut roots, mut bindings, mut edges) =
            (true, RootMap::new(), Vec::new(), Vec::new());
        for &sp in &self.livespecs {
            let f = &ast.functions[ast.fnspecs[sp].sf];
            let opaque = f.is_export || f.is_thread;
            for &p in &ast.fnspecs[sp].params {
                admit_root(ast, cap, &mut roots, p, opaque);
            }
        }
        walk_specs(ast, &self.livespecs, |clr, n| {
            let node = &ast.nodes[n];
            if let NodeKind::VarDecl { inits, .. } = &node.kind {
                let eq = node.defs.len() == inits.len();
                for (i, &d) in node.defs.iter().enumerate() {
                    if admit_root(ast, cap, &mut roots, d, false) {
                        bindings.push((d, eq.then_some(inits[i])));
                    }
                }
            }
            if let Some(ci) = &node.call_info {
                let plain = ci.builtin < 0 && ci.dispatch.is_empty();
                for k in ci_callees(ci) {
                    if let Some(c) = clr.filter(|&c| k != c && self.sinfo.contains_key(&k)) {
                        edges.push((c, k));
                    }
                    if !plain || Some(k) != ci.spec {
                        for &p in &ast.fnspecs[k].params {
                            admit_root(ast, cap, &mut roots, p, true);
                        }
                    }
                }
                if let Some(spec) = ci.spec.filter(|_| plain) {
                    let an = self.call_arg_nodes(n, ast.fnspecs[spec].params.len());
                    for (i, &p) in ast.fnspecs[spec].params.iter().enumerate() {
                        if admit_root(ast, cap, &mut roots, p, false) {
                            bindings.push((p, an.get(i).copied()));
                        }
                    }
                }
                if let NodeKind::Call { args, .. } = &node.kind {
                    for (&p, &arg) in ci.fv_params.iter().zip(args) {
                        if admit_root(ast, cap, &mut roots, p, false) {
                            bindings.push((p, Some(arg)));
                        }
                    }
                }
            }
        });
        while std::mem::take(&mut changed) {
            for &(v, arg) in &bindings {
                if !roots[&v].1 {
                    let from = root_value(ast, &roots, arg);
                    let to = roots.get_mut(&v).unwrap();
                    let conf = from.0.is_some() && to.0.is_some() && from.0 != to.0;
                    if from.1 || conf {
                        changed |= !std::mem::replace(&mut to.1, true);
                    } else if to.0.is_none() && from.0.is_some() {
                        to.0 = from.0;
                        changed = true;
                    }
                }
            }
        }
        for &sp in &self.livespecs {
            for &p in &self.ast.fnspecs[sp].params {
                if let Some(&(Some(o), false)) = roots.get(&p) {
                    self.knownrootparams.insert(p, o);
                    self.sinfo.get_mut(&sp).unwrap().globals.insert(o);
                }
            }
        }
        changed = true;
        while std::mem::take(&mut changed) {
            for &(clr, callee) in &edges {
                for g in self.sinfo[&callee].globals.clone() {
                    changed |= self.sinfo.get_mut(&clr).unwrap().globals.insert(g);
                }
            }
        }
    }

    pub fn find_split_root_params(&mut self) {
        let (ast, cap) = (&self.ast, &self.capturedvars);
        let (mut standsfor, mut fixed) = (HashMap::new(), HashSet::new());
        let mut forwards = HashMap::<VarDefId, Vec<VarDefId>>::new();
        for &sp in &self.livespecs {
            let spec = &ast.fnspecs[sp];
            if ast.functions[spec.sf].is_export || ast.functions[spec.sf].is_thread {
                fixed.extend(&spec.params);
            }
            for &p in &spec.params {
                if is_split_cand(ast, cap, p) && !self.knownrootparams.contains_key(&p) {
                    standsfor.insert(p, p);
                }
            }
        }
        let mut handled = HashSet::new();
        walk_specs(ast, &self.livespecs, |_, n| {
            let (kind, ci) = (&ast.nodes[n].kind, &ast.nodes[n].call_info);
            if let NodeKind::VarDecl { inits, .. } = kind
                && ast.nodes[n].defs.len() == inits.len()
            {
                for (&d, &init) in ast.nodes[n].defs.iter().zip(inits) {
                    sbind(self, cap, &mut standsfor, &mut handled, d, init);
                }
            }
            if let Some(ci) = ci {
                if ci.fv_body.is_some()
                    && let NodeKind::Call { args, .. } = kind
                {
                    for (&p, &arg) in ci.fv_params.iter().zip(args) {
                        sbind(self, cap, &mut standsfor, &mut handled, p, arg);
                    }
                }
                let plain = ci.builtin < 0 && ci.dispatch.is_empty();
                for k in ci_callees(ci) {
                    if !plain || Some(k) != ci.spec {
                        fixed.extend(&ast.fnspecs[k].params);
                    }
                }
                if let Some(spec) = ci.spec.filter(|_| plain) {
                    let an = self.call_arg_nodes(n, ast.fnspecs[spec].params.len());
                    for (i, &p) in ast.fnspecs[spec].params.iter().enumerate() {
                        if let Some(g) = an
                            .get(i)
                            .copied()
                            .and_then(|a| grp(ast, &standsfor, a).filter(|_| handled.insert(a)))
                        {
                            forwards.entry(g).or_default().push(p);
                        }
                    }
                }
                for (_, v) in &ci.fv_remap {
                    standsfor.get(v).map(|&p| fixed.insert(p));
                }
            }
            if let NodeKind::Dot { obj, .. } = kind
                && ast.nodes[n].is_field()
                && grp(ast, &standsfor, *obj).is_some()
            {
                handled.insert(*obj);
            }
            if !handled.contains(&n) {
                grp(ast, &standsfor, n).map(|p| fixed.insert(p));
            }
        });
        let mut changed = true;
        while std::mem::take(&mut changed) {
            for (&p, ks) in &forwards {
                if !fixed.contains(&p)
                    && ks
                        .iter()
                        .any(|k| standsfor.get(k) != Some(k) || fixed.contains(k))
                {
                    fixed.insert(p);
                    changed = true;
                }
            }
        }
        for (&v, &p) in &standsfor {
            (v == p && !fixed.contains(&p)).then(|| self.splitroots.insert(p));
        }
    }

    pub fn is_cname(x: &str) -> bool {
        let mut c = x.bytes();
        matches!(c.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
            && c.all(|b| matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_'))
    }

    pub fn named_root_desc(v: &str) -> String {
        let Some(s) = v
            .strip_prefix("(&")
            .and_then(|s| s.strip_suffix(')'))
            .or_else(|| v.strip_prefix('&'))
        else {
            return String::new();
        };
        let chk = s.strip_prefix("GS_GL->").unwrap_or(s);
        if !chk.is_empty() && Self::is_cname(chk) {
            s.into()
        } else {
            String::new()
        }
    }

    pub fn push_root_members(&mut self, args: &mut Vec<String>, t: TypeId, mut v: String) {
        let mut desc = Self::named_root_desc(&v);
        if desc.is_empty() {
            if !Self::is_cname(&v) {
                let (x, ct) = (self.t(), self.ct(t, false));
                self.l(format!("{ct} {x} = {v};"));
                v = x;
            }
            desc = format!("(*{v})");
        }
        let TypeKind::Ref { sub, .. } = self.ast.types[t].kind else {
            unreachable!()
        };
        let ri = self.si(sub);
        let (st, line) = (self.ast.structinsts[ri].st, self.ast.types[t].line);
        for (f, &ft) in self.ast.structinsts[ri].ftypes.clone().iter().enumerate() {
            let Some(ft) = ft else { continue };
            let name = Self::sanitize(&self.ast.structs[st].fields[f].name);
            let m = format!("{desc}.{name}");
            let rt = self.ast.ref_to(ft, line, false);
            let fs = self.param_fields(rt, false);
            if fs.is_empty() {
                args.push(m);
            } else {
                for (_, mem) in fs {
                    args.push(format!("{m}.{mem}"));
                }
            }
        }
    }

    pub fn collect_specs(&mut self) {
        self.livespecs = (0..self.ast.fnspecs.len())
            .filter(|&sp| self.ast.fnspecs[sp].live && self.ast.fnspecs[sp].body.is_some())
            .collect();
        let mut nc: HashMap<String, usize> = HashMap::new();
        for &sp in &self.livespecs {
            let qn = self.ast.functions[self.ast.fnspecs[sp].sf].qname.clone();
            *nc.entry(qn).or_default() += 1;
        }
        for &sp in &self.livespecs.clone() {
            let (sf, needs, rets) = (
                self.ast.fnspecs[sp].sf,
                self.ast.fnspecs[sp].needs.clone(),
                self.ast.fnspecs[sp].rets.clone(),
            );
            let (ns, name, qname, f_line, is_export) = {
                let decl = &self.ast.functions[sf];
                (
                    decl.ns.clone(),
                    decl.name.clone(),
                    decl.qname.clone(),
                    decl.line,
                    decl.is_export,
                )
            };
            let mut base = Self::sanitize_ns(&ns, &name);
            if nc[&qname] > 1 {
                let _ = write!(base, "_{sp}");
            }
            let located = self.ast.stdlib_file(f_line.file_idx)
                && !is_export
                && Some(sf) != self.ast.main_function();
            let cret = rets
                .iter()
                .position(|&t| is_sf(self, t))
                .map_or(-1, |i| i as i32);
            for t in needs {
                let id = (self.fromids.len() + 1) as i32;
                self.fromids.entry(t).or_insert(id);
            }
            let cname = self.unique(base);
            let s = SpecInfo {
                cname,
                hasrf: !self.ast.fnspecs[sp].needs.is_empty(),
                located,
                cret,
                ..Default::default()
            };
            self.sinfo.insert(sp, s);
        }
        let mut callees: HashMap<FnSpecId, Vec<(FnSpecId, Option<NodeId>)>> = HashMap::new();
        for &sp in &self.livespecs.clone() {
            let mut calls = Vec::new();
            let (mut seen, mut namedtypes, mut seencalls) =
                (HashSet::new(), HashSet::new(), HashSet::new());
            let mut needssp = has_stk(self, &self.ast.fnspecs[sp]);
            let mut readsalltops = false;
            let mut stk = self.ast.fnspecs[sp].body.into_iter().collect::<Vec<_>>();
            while let Some(n) = stk.pop() {
                crate::clone::walk::node_named_arrays(
                    self.ast,
                    n,
                    &mut namedtypes,
                    &mut |a, length| {
                        if length {
                            self.sinfo.get_mut(&sp).unwrap().globals.insert(a);
                        }
                    },
                );
                if let Some(v) = ident_vdef(self.ast, n) {
                    let vd = &self.ast.vardefs[v];
                    let fat = is_fat(self, vd);
                    let si = self.sinfo.get_mut(&sp).unwrap();
                    if vd.owner_spec != Some(sp) && !vd.is_global && seen.insert(v) {
                        si.freevars.push(v);
                    }
                    if fat {
                        si.globals.insert(v);
                    }
                }
                if let Some(et) = self.ast.nodes[n].expr_type
                    && !matches!(
                        self.ast.types[et].kind,
                        TypeKind::Void | TypeKind::Fn { .. } | TypeKind::Generic { .. }
                    )
                    && self.needs_stack(et)
                {
                    needssp = true;
                }
                if let NodeKind::ArrayLit { .. } = self.ast.nodes[n].kind
                    && let Some(et) = self.ast.nodes[n].expr_type
                    && let TypeKind::Slice { sub } = self.ast.types[et].kind
                    && self.is_fix(sub)
                {
                    needssp |= self.lit_count(n) > NATIVE_VALUE_LIMIT / self.fixed_size(sub).max(1);
                }
                if let NodeKind::MatchExpr { arms, .. } = &self.ast.nodes[n].kind {
                    for arm in arms.clone() {
                        if let Some(bt) = arm.binder.and_then(|b| self.ast.vardefs[b].ty) {
                            needssp |= self.needs_stack(bt);
                        }
                    }
                }
                if let Some(from) = self.adt_from(n) {
                    needssp |= self.needs_stack(from);
                }
                if let Some(ci) = self.ast.nodes[n].call_info.clone() {
                    if let Some(spec) = ci.spec {
                        let f = &self.ast.functions[self.ast.fnspecs[spec].sf];
                        readsalltops |= f.is_extern && f.reads_all_tops;
                    }
                    let e = (!ci.fv_remap.is_empty()).then_some(n);
                    for k in ci_callees(&ci) {
                        let ext = k != sp && self.sinfo.contains_key(&k);
                        let ok = Some(k) != ci.spec || ci.builtin < 0;
                        if ext && ok && seencalls.insert((k, e)) {
                            calls.push((k, e));
                        }
                    }
                    let bk = (ci.builtin >= 0)
                        .then(|| crate::builtins::builtin_by_kind(ci.builtin).kind);
                    needssp |= matches!(
                        bk,
                        Some(
                            crate::builtins::BuiltinKind::Print
                                | crate::builtins::BuiltinKind::ThreadSpawn
                                | crate::builtins::BuiltinKind::ThreadSpawnContained
                        )
                    );
                    for &rt in &ci.ret_types {
                        needssp |= self.needs_stack(rt);
                    }
                    if bk == Some(crate::builtins::BuiltinKind::Format) {
                        let an = self.ast.arg_nodes(n);
                        if let Some(mut recv) =
                            an.first().and_then(|&a| self.ast.nodes[a].expr_type)
                        {
                            if let TypeKind::Ref { sub, .. } = self.ast.types[recv].kind {
                                recv = sub;
                            }
                            if self.ast.types[recv].is_array_kind(crate::token::ArrayKind::Limited)
                            {
                                for &a in &an[1..] {
                                    let ctx = self.fmt_context(n, a);
                                    let at = self.ast.nodes[a].expr_type.unwrap();
                                    needssp |= !self.simple_text(ctx, at);
                                }
                            }
                        }
                    }
                    if !ci.dispatch.is_empty() {
                        let pos = ci.dispatch_arg.max(0) as usize;
                        let nparams = self.ast.fnspecs[ci.dispatch[0]].params.len();
                        let an = self.call_arg_nodes(n, nparams);
                        if let Some(mut st) = an.get(pos).and_then(|&a| self.ast.nodes[a].expr_type)
                        {
                            if let TypeKind::Ref { sub, .. } = self.ast.types[st].kind {
                                st = sub;
                            }
                            if matches!(
                                self.ast.types[st].kind,
                                TypeKind::Enum { varmode: true, .. }
                            ) {
                                for &d in &ci.dispatch {
                                    needssp |=
                                        !is_ref(self.ast, Some(self.ast.fnspecs[d].arg_types[pos]));
                                }
                            }
                        }
                    }
                }
                crate::clone::walk::run_children(self.ast, n, |c| stk.push(c));
            }
            let si = self.sinfo.get_mut(&sp).unwrap();
            si.needssp |= needssp;
            si.readsalltops |= readsalltops;
            callees.insert(sp, calls);
        }
        let mut changed = true;
        while std::mem::take(&mut changed) {
            for &sp in &self.livespecs {
                for (callee, call_n) in callees[&sp].clone() {
                    let ki = self.sinfo[&callee].clone();
                    let si = self.sinfo.get_mut(&sp).unwrap();
                    for fv in ki.freevars {
                        let v = fv_remap(self.ast, call_n, fv);
                        if self.ast.vardefs[v].owner_spec != Some(sp) && !si.freevars.contains(&v) {
                            si.freevars.push(v);
                            changed = true;
                        }
                    }
                    for g in ki.globals {
                        changed |= si.globals.insert(g);
                    }
                    changed |= !si.needssp && ki.needssp;
                    si.needssp |= ki.needssp;
                    changed |= !si.readsalltops && ki.readsalltops;
                    si.readsalltops |= ki.readsalltops;
                }
            }
        }
    }
}
