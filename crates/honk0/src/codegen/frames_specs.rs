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
fn sbind(a: &Ast, c: &BTreeSet<VarDefId>, sf: &mut VMap, h: &mut NSet, x: VarDefId, y: NodeId) {
    if is_split_cand(a, c, x)
        && a.vardefs[x].ty == a.nodes[y].expr_type
        && let Some(p) = grp(a, sf, y)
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

fn pname(cg: &mut CodeGen, vd: VarDefId, pfx: &str, i: usize, d: bool) -> String {
    cond!(d, cg.local_name(vd), format!("{pfx}{i}"))
}
fn pfields(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|&(a, b)| (a.into(), b.into())).collect()
}
fn rl_ptr(cg: &mut CodeGen, t: TypeId) -> String {
    let rz = cg.is_resz(t) && cg.is_frame_obj(t);
    cond!(rz, cg.ct(t, true), "gs_i64".into())
}

const POOL_FIELDS: [(&str, &str); 4] = [
    ("gs_rhdr *", "hdr"),
    ("gs_stack *", "stk"),
    ("gs_rhdr *", "fl"),
    ("gs_stack *", "flstk"),
];
const SLICE_FIELDS: [(&str, &str); 2] = [("void *", "data"), ("int64_t ", "len")];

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
        crate::clone::children(ast, n, |c| stk.push(c));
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

    pub fn handed_stacks(&self, n: NodeId) -> String {
        let (ast, mut c, mut comp) = (&self.ast, strip_bitand(self.ast, n), None);
        while let NodeKind::Dot { obj, .. } = ast.nodes[c].kind {
            if !ast.nodes[c].is_field() {
                return String::new();
            }
            comp = Some(c);
            c = obj;
            let is_r = is_ref(ast, ast.nodes[c].expr_type);
            if !matches!(ast.nodes[c].kind, NodeKind::Ident { .. }) && is_r {
                return String::new();
            }
        }
        let mut v = ident_vdef(ast, c);
        if let (Some(cur), Some(cp)) = (v, comp) {
            let (vd, fi) = (&ast.vardefs[cur], ast.nodes[cp].field_idx);
            if fi >= 0 && vd.ty.is_some_and(|t| self.is_root(t)) {
                v = vd.components.get(fi as usize).copied();
            }
        }
        while let Some(&tg) = v.and_then(|cur| self.refalias.get(&cur)) {
            v = Some(tg);
        }
        let Some((v, vt)) = v.and_then(|v| ast.vardefs[v].ty.map(|t| (v, t))) else {
            return String::new();
        };
        let vd = &ast.vardefs[v];
        let bad_v = !vd.is_global && !self.vnames.contains_key(&v);
        let bad_t = !self.is_resz(vt) && (!self.is_fat_ref(vt) || vd.is_var);
        if bad_v || bad_t {
            return String::new();
        }
        let vn = self
            .vnames
            .get(&v)
            .or(self.gnames.get(&v))
            .map_or("", |s| s);
        let vstk = self.vstk.get(&v).or(self.gstks.get(&v)).map_or("", |s| s);
        let mut flstk = String::new();
        let stk = if vd.reusable != 0 {
            let pool = self.vpool.get(&v).or(self.gpools.get(&v));
            flstk = pool.map_or_else(|| format!("{vn}.flstk"), |p| p.1.clone());
            cond!(pool.is_some(), vstk.into(), format!("{vn}.stk"))
        } else if self.is_resz(vt) {
            vstk.into()
        } else {
            let pfx = match () {
                _ if self.splitroots.contains(&v) => "(&",
                _ if self.fvptr.contains(&v) => "(*",
                _ => "",
            };
            let sfx = cond!(pfx.is_empty(), ".stk", ").stk");
            format!("{pfx}{vn}{sfx}")
        };
        cond!(
            stk.is_empty(),
            String::new(),
            format!("{stk}\x01{flstk}\x01")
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
        for (i, &pt) in self.ast.fnspecs[callee].arg_types.iter().enumerate() {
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
                    let an = ast.arg_nodes(n);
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
                    sbind(ast, cap, &mut standsfor, &mut handled, d, init);
                }
            }
            if let Some(ci) = ci {
                if ci.fv_body.is_some()
                    && let NodeKind::Call { args, .. } = kind
                {
                    for (&p, &arg) in ci.fv_params.iter().zip(args) {
                        sbind(ast, cap, &mut standsfor, &mut handled, p, arg);
                    }
                }
                let plain = ci.builtin < 0 && ci.dispatch.is_empty();
                for k in ci_callees(ci) {
                    if !plain || Some(k) != ci.spec {
                        fixed.extend(&ast.fnspecs[k].params);
                    }
                }
                if let Some(spec) = ci.spec.filter(|_| plain) {
                    let an = ast.arg_nodes(n);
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
        let s = v
            .strip_prefix("(&")
            .and_then(|s| s.strip_suffix(')'))
            .or_else(|| v.strip_prefix('&'))
            .unwrap_or(v);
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
            let (mut seen, mut seencalls) = (HashSet::new(), HashSet::new());
            let needssp = has_stk(self, &self.ast.fnspecs[sp]);
            if needssp {
                self.sinfo.get_mut(&sp).unwrap().needssp = true;
            }
            let body = self.ast.fnspecs[sp].body;
            let mut stk = body.into_iter().collect::<Vec<_>>();
            while let Some(n) = stk.pop() {
                if let Some(a) = self.ast.nodes[n]
                    .expr_type
                    .and_then(|t| self.ast.types[t].ix.as_ref()?.arr)
                {
                    self.sinfo.get_mut(&sp).unwrap().globals.insert(a);
                }
                if let Some(v) = ident_vdef(self.ast, n) {
                    let (owner_spec, is_global) = (
                        self.ast.vardefs[v].owner_spec,
                        self.ast.vardefs[v].is_global,
                    );
                    let fat = is_fat(self, &self.ast.vardefs[v]);
                    let si = self.sinfo.get_mut(&sp).unwrap();
                    if owner_spec.is_some_and(|os| os != sp) && !is_global && seen.insert(v) {
                        si.freevars.push(v);
                    }
                    if fat {
                        si.globals.insert(v);
                    }
                }
                if let Some(ci) = &self.ast.nodes[n].call_info {
                    let e = (!ci.fv_remap.is_empty()).then_some(n);
                    for k in ci_callees(ci) {
                        let ext = k != sp && self.sinfo.contains_key(&k);
                        let ok = Some(k) != ci.spec || ci.builtin < 0;
                        if ext && ok && seencalls.insert((k, e)) {
                            calls.push((k, e));
                        }
                    }
                }
                crate::clone::children(self.ast, n, |c| stk.push(c));
            }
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

    pub fn param_fields(&mut self, t: TypeId, pool: bool) -> Vec<(String, String)> {
        pfields(match () {
            _ if pool => &POOL_FIELDS,
            _ if self.is_fat_ref(t) => &POOL_FIELDS[..2],
            _ if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) => &SLICE_FIELDS,
            _ => &[],
        })
    }

    pub fn push_arg(&mut self, args: &mut Vec<String>, t: TypeId, pool: bool, v: &str) {
        let fs = self.param_fields(t, pool);
        if fs.is_empty() {
            return args.push(v.into());
        }
        let mut x = v.to_string();
        if !Self::is_cname(v) {
            let ty = cond!(pool, "gs_pref".into(), self.ct(t, false));
            x = self.t();
            self.l(format!("{ty} {x} = {v};"));
        }
        for (_, f) in fs {
            args.push(format!("{x}.{f}"));
        }
    }

    fn add_val(&mut self, p: &mut Vec<String>, t: TypeId, ct: &str, pn: &str, fl: (bool, bool)) {
        let (pool, d) = fl;
        let fs = self.param_fields(t, pool);
        if fs.is_empty() {
            return p.push(format!("{ct} {pn}"));
        }
        let mut sets = String::new();
        for (f_ty, f_name) in fs {
            let base = format!("{pn}_{f_name}");
            let m = if d { self.unique2(&base) } else { base };
            p.push(format!("{f_ty}{m}"));
            let _ = write!(sets, " {pn}.{f_name} = {m};");
        }
        d.then(|| writeln!(self.paramcopies, "    {ct} {pn};{sets}"));
    }

    fn emit_split_root(&mut self, p: &mut Vec<String>, pt: TypeId, pn: &str, d: bool) {
        let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind else {
            unreachable!()
        };
        let ri = self.si(sub);
        let mut sets = String::new();
        let (line, st) = (self.ast.types[pt].line, self.ast.structinsts[ri].st);
        for (f, &ft_opt) in self.ast.structinsts[ri].ftypes.clone().iter().enumerate() {
            let Some(ft) = ft_opt else { continue };
            let rt = self.ast.ref_to(ft, line, false);
            let fn_name = Self::sanitize(&self.ast.structs[st].fields[f].name);
            let mut fs = self.param_fields(rt, false);
            if fs.is_empty() {
                fs.push((format!("{} ", self.ct(rt, true)), String::new()));
            }
            for (c_ty, member) in fs {
                let (mut path, mut base) = (fn_name.clone(), format!("{pn}_{fn_name}"));
                if !member.is_empty() {
                    path = format!("{fn_name}.{member}");
                    base = format!("{pn}_{fn_name}_{member}");
                }
                let m = if d { self.unique2(&base) } else { base };
                p.push(format!("{c_ty}{m}"));
                let _ = write!(sets, " {pn}.{path} = {m};");
            }
        }
        if d {
            let ct = self.ct(sub, false);
            let _ = writeln!(self.paramcopies, "    {ct} {pn};{sets}");
        }
    }

    fn emit_p(&mut self, p: &mut Vec<String>, n: &str, v: VarDefId, t: TypeId, fl: u8) {
        let (d, is_fv, pool) = (fl & 1 != 0, fl & 2 != 0, fl & 4 != 0);
        if pool {
            self.emit_core_types();
            self.add_val(p, t, "gs_pref", n, (true, d));
        } else if !is_fv && self.splitroots.contains(&v) {
            self.emit_split_root(p, t, n, d);
        } else if self.is_resz(t) {
            self.emit_core_types();
            let (st, star) = (format!("{n}_stk"), if is_fv { "*" } else { "" });
            p.push(format!("{} {star}{n}", self.rz_ct(t)));
            p.push(format!("gs_stack *{st}"));
            if d {
                self.vstk.insert(v, st);
                is_fv.then(|| self.fvptr.insert(v));
            }
        } else if self.is_bytes_t(t) {
            p.push(format!("uint8_t *{n}"));
        } else if !is_fv && !self.is_large_fixed(t) {
            let ct = self.ct(t, true);
            self.add_val(p, t, &ct, n, (false, d));
        } else {
            let ty = cond!(is_fv, self.var_ct(v), self.ct(t, true));
            p.push(format!("{ty} *{n}"));
            d.then(|| self.fvptr.insert(v));
        }
    }

    pub fn sig_params(&mut self, sp: FnSpecId, decls: bool, er: bool) -> String {
        decls.then(|| self.paramcopies.clear());
        let mut p = Vec::new();
        let params = self.ast.fnspecs[sp].params.clone();
        let arg_types = self.ast.fnspecs[sp].arg_types.clone();
        for (i, (&vd, &pt)) in params.iter().zip(&arg_types).enumerate() {
            let n = pname(self, vd, "p", i, decls);
            let fl = decls as u8 | ((self.is_pool_param(sp, i) as u8) << 2);
            self.emit_p(&mut p, &n, vd, pt, fl);
        }
        for (i, &fv) in self.sinfo[&sp].freevars.clone().iter().enumerate() {
            let (reusable, fv_ty) = (
                self.ast.vardefs[fv].reusable,
                self.ast.vardefs[fv].ty.expect("fv type"),
            );
            let n = pname(self, fv, "fv", i, decls);
            let fl = decls as u8 | 2 | (((reusable != 0) as u8) << 2);
            self.emit_p(&mut p, &n, fv, fv_ty, fl);
        }
        let cret = self.sinfo[&sp].cret;
        for (i, &rt) in self.ast.fnspecs[sp].rets.clone().iter().enumerate() {
            let resz_or_er = self.is_resz(rt) || (er && i == 0);
            (resz_or_er || self.is_bytes_t(rt)).then(|| p.push(format!("gs_stack *gs_dst{i}")));
            if resz_or_er {
                p.push(format!("{} *gs_rl{i}", rl_ptr(self, rt)));
            } else if !self.is_bytes_t(rt) && (i as i32) != cret {
                p.push(format!("{} *gs_r{i}", self.ct(rt, true)));
            }
        }
        let si = &self.sinfo[&sp];
        si.needssp.then(|| p.push("int64_t gs_sp".into()));
        si.located.then(|| p.push("const gs_loc *gs_at".into()));
        cond!(p.is_empty(), "void".into(), p.join(", "))
    }

    pub fn sig_ret(&mut self, sp: FnSpecId) -> String {
        let c = self.sinfo[&sp].cret;
        if c >= 0 {
            let rt = self.ast.fnspecs[sp].rets[c as usize];
            self.ct(rt, false)
        } else {
            "void".into()
        }
    }
}
