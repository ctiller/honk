use std::collections::{HashMap, HashSet};

use super::state::*;
use crate::ast::*;
use crate::diag::{DiagLoc, Line};

pub struct GlobalReach<'a, 'b> {
    pub tc: &'a mut TypeCheck<'b>,
    pub arr: VarDefId,
    pub arrtype: Option<TypeId>,
    pub bycontainer: &'a HashMap<Option<VarDefId>, Vec<usize>>,
    pub held: HashSet<VarDefId>,
    pub rooted: HashSet<(VarDefId, bool)>,
}

impl<'a, 'b> GlobalReach<'a, 'b> {
    pub fn fits(&mut self, pointee: Option<TypeId>, byteview: bool) -> bool {
        if byteview {
            return self.arrtype.is_some_and(|at| self.tc.viewable(at));
        }
        let Some(pt) = pointee else { return true };
        self.arrtype.is_none_or(|at| self.tc.can_contain(at, pt))
    }

    pub fn root(
        &mut self,
        r: Option<VarDefId>,
        exact: bool,
        from: Option<VarDefId>,
        pointee: Option<TypeId>,
        byteview: bool,
    ) -> bool {
        if self.tc.is_class_root(r) {
            return self.class(r.unwrap(), exact, pointee, byteview);
        }
        if exact {
            return r == Some(self.arr);
        }
        if let Some(f) = from
            && !self.tc.is_temp(Some(f))
        {
            return self.holds(Some(f), None);
        }
        self.fits(pointee, byteview)
    }

    pub fn class(
        &mut self,
        cr: VarDefId,
        exact: bool,
        pointee: Option<TypeId>,
        byteview: bool,
    ) -> bool {
        if !self.rooted.insert((cr, exact)) {
            return false;
        }
        let uses = self.tc.classuses.get(&cr).cloned();
        let Some(uses) = uses else { return false };
        for u in &uses {
            if u.src.is_some() && self.holds(u.src, None) {
                return true;
            }
            for a in &u.roots.alts {
                if let Some(src) = u.src
                    && self.covered(src, a.root, a.exact)
                {
                    continue;
                }
                if self.root(
                    a.root,
                    a.exact && exact,
                    a.from,
                    pointee,
                    byteview || u.byteview,
                ) {
                    return true;
                }
            }
        }
        false
    }

    pub fn holds(&mut self, x: Option<VarDefId>, mut where_line: Option<&mut Line>) -> bool {
        let Some(x_id) = x else { return false };
        if !self.held.insert(x_id) {
            return false;
        }
        if let Some(xty) = self.tc.ast.vardefs[x_id].ty
            && self.tc.class_of(xty) == SizeClass::Root
        {
            let comps = self.tc.ast.vardefs[x_id].components.clone();
            for c in comps {
                if self.holds(Some(c), where_line.as_deref_mut()) {
                    return true;
                }
            }
        }
        if self.tc.is_class_root(Some(x_id)) {
            if let Some(uses) = self.tc.classuses.get(&x_id).cloned() {
                for u in &uses {
                    for a in &u.roots.alts {
                        if !a.exact || (a.root.is_some() && self.holds(a.root, None)) {
                            return true;
                        }
                    }
                }
            }
            return false;
        }
        if let Some(indices) = self.bycontainer.get(&Some(x_id)).cloned() {
            for i in indices {
                let e = self.tc.madestores[i].clone();
                if !self.event(&e) {
                    continue;
                }
                if let Some(w) = where_line.as_deref_mut() {
                    *w = e.at;
                }
                return true;
            }
        }
        if let Some(xty) = self.tc.ast.vardefs[x_id].ty
            && is_ref_or_slice(&self.tc.ast.types[xty])
            && self.tc.ast.vardefs[x_id].ref_root_known
        {
            let alts = self.tc.ast.vardefs[x_id].ref_prov.roots.alts.clone();
            let byteview = self.tc.ast.vardefs[x_id].ref_prov.byte_view;
            let pty = self.tc.pointee_of(xty);
            let line = self.tc.ast.vardefs[x_id].line;
            for a in &alts {
                if !self.root(a.root, a.exact, a.from, Some(pty), byteview) {
                    continue;
                }
                if let Some(w) = where_line.as_deref_mut() {
                    *w = line;
                }
                return true;
            }
        }
        false
    }

    pub fn event(&mut self, e: &StoreEvent) -> bool {
        if let Some(src) = e.src {
            if self.holds(Some(src), None) {
                return true;
            }
            if self.covered(src, e.root, e.exact) {
                return false;
            }
        }
        self.root(e.root, e.exact, None, e.pointee, e.byte_view)
    }

    pub fn covered(&self, src: VarDefId, root: Option<VarDefId>, exact: bool) -> bool {
        let src_def = &self.tc.ast.vardefs[src];
        if !exact && (root == Some(src) || (root.is_none() && src_def.is_global)) {
            return true;
        }
        src_def
            .contents
            .alts
            .iter()
            .any(|c| c.root == root && (exact || !c.exact))
    }
}

impl<'a> TypeCheck<'a> {
    pub fn check_global_shrinks(&mut self) {
        if self.globalshrinks.is_empty() {
            return;
        }
        let mut bycontainer: HashMap<Option<VarDefId>, Vec<usize>> = HashMap::new();
        for i in 0..self.madestores.len() {
            bycontainer
                .entry(self.madestores[i].container)
                .or_default()
                .push(i);
        }
        let global_shrinks = self.globalshrinks.clone();
        for gs in global_shrinks {
            self.check_item(|tc| {
                let mut arrays: Vec<VarDefId> = Vec::new();
                if let Some(bound) = gs.bound {
                    let globals = tc.ast.globals.clone();
                    for g in globals {
                        if matches!(&tc.ast.nodes[g].kind, NodeKind::VarDecl { .. }) {
                            let defs = tc.ast.nodes[g].defs.clone();
                            for gd in defs {
                                consider_global(tc, gd, bound, &mut arrays);
                                let components = tc.ast.vardefs[gd].components.clone();
                                for c in components {
                                    consider_global(tc, c, bound, &mut arrays);
                                }
                            }
                        }
                    }
                } else {
                    arrays.push(gs.arr);
                }

                for arr in arrays {
                    let arrtype = gs
                        .bound
                        .unwrap_or_else(|| tc.load_type(tc.ast.vardefs[arr].ty.unwrap()));
                    let globals = tc.ast.globals.clone();
                    for g in globals {
                        if matches!(&tc.ast.nodes[g].kind, NodeKind::VarDecl { .. }) {
                            let defs = tc.ast.nodes[g].defs.clone();
                            for gd in defs {
                                let gd_ty_opt = tc.ast.vardefs[gd].ty;
                                if gd == arr || gd_ty_opt.is_none_or(|t| !tc.holds_plain_ref(t)) {
                                    continue;
                                }
                                let mut ps = Vec::new();
                                tc.ref_pointees(gd_ty_opt.unwrap(), &mut ps);
                                let fits = ps.iter().any(|&pt| {
                                    (is_u8(&tc.ast.types[pt]) && tc.viewable(arrtype))
                                        || tc.can_contain(arrtype, pt)
                                });
                                if !fits {
                                    continue;
                                }
                                let into = format!(
                                    "{}: global {} may hold a reference into {}",
                                    gs.prefix,
                                    tc.ast.vardefs[gd].name,
                                    if gs.bound.is_some() {
                                        &tc.ast.vardefs[arr].name
                                    } else {
                                        "it"
                                    }
                                );
                                let mut reach = GlobalReach {
                                    tc,
                                    arr,
                                    arrtype: Some(arrtype),
                                    bycontainer: &bycontainer,
                                    held: HashSet::new(),
                                    rooted: HashSet::new(),
                                };
                                let mut where_line = Line::default();
                                if !reach.holds(Some(gd), Some(&mut where_line)) {
                                    continue;
                                }
                                let where_str = reach.tc.where_line(where_line);
                                reach.tc.error_in(
                                    DiagLoc::from(gs.at),
                                    format!("{into}, stored at {where_str} (§5.1)"),
                                    gs.chain.clone(),
                                );
                            }
                        }
                    }
                }
            });
        }
    }

    pub fn check_shrink_holders(
        &mut self,
        at: NodeId,
        op: &str,
        root: VarDefId,
        what: &str,
        bound: Option<TypeId>,
    ) {
        self.check_held_shrinks(at, op, root, what, false, bound);
        let root_depth = self.depth(Some(root));
        let has_bound = bound.is_some();
        let mut err: Option<(String, VarDefId, bool)> = None;
        let mut whole: Option<VarDefId> = None;
        // What the shrink is made through: its receiver, or its call's
        // arguments.
        let (through, passed) = self.shrink_receivers(at);

        self.shrink_scan_vars(|tc, v| {
            if err.is_some() || v == root || tc.ast.vardefs[v].ty.is_none() {
                return;
            }
            let ty = tc.ast.vardefs[v].ty.unwrap();
            if !is_ref_or_slice(&tc.ast.types[ty]) {
                return;
            }
            if let TypeKind::Ref { sub, .. } = tc.ast.types[ty].kind
                && tc.contains_grow_shrink(sub)
            {
                // A live reference to the whole array is a borrow of it,
                // which a shrink not made through it conflicts with (§5.1
                // rule 4, §9.6).
                if whole.is_none()
                    && Some(v) != through
                    && !passed.contains(&v)
                    && tc.ast.vardefs[v].ref_prov.roots.any(|a| a.root == Some(root) && a.slotread)
                    && tc.used_after(v)
                {
                    whole = Some(v);
                }
                return;
            }
            if tc.param_beside_instance_storage(v, root) {
                // The caller's call is the excl use: it judges the argument.
                if tc.used_after(v)
                    && let Some(spec) = tc.cur_real_frame().spec
                {
                    let ls = LiveShrink {
                        shrunk: Some(root),
                        bound,
                        live: Some(v),
                        pointee: Some(tc.pointee_of(ty)),
                        name: tc.ast.vardefs[v].name.clone(),
                        by_param: true,
                        ..Default::default()
                    };
                    tc.note_live_shrink(ls, spec);
                }
                return;
            }
            let pointee = tc.pointee_of(ty);
            let byteview = tc.ast.vardefs[v].ref_prov.byte_view;
            let may_free = tc.shrink_may_free(root, bound, false, Some(pointee), byteview);
            let ref_prov = tc.ast.vardefs[v].ref_prov.clone();
            let into = may_free
                && (ref_prov.roots.any(|a| {
                    !tc.different_components(a.root, a.exact || a.projected, Some(root), !has_bound)
                        && !a.slotread
                        && (a.root == Some(root) || (!a.exact && tc.depth(a.root) >= root_depth))
                }) || tc.ref_may_retarget(v, root));
            let is_ref_to_slice = matches!(
                tc.ast.types[ty].kind,
                TypeKind::Ref { sub, .. } if matches!(tc.ast.types[sub].kind, TypeKind::Slice { .. })
            );
            let via = !into
                && is_ref_to_slice
                && tc.held_refs_may_point_into(Some(v), &ref_prov, ty, root, bound, false);
            if (!into && !via) || !tc.used_after(v) {
                return;
            }
            err = Some((tc.ast.vardefs[v].name.clone(), v, via));
        });

        if err.is_none()
            && let Some(v) = whole
        {
            let vname = self.ast.vardefs[v].name.clone();
            self.error(
                at,
                format!("cannot {op} while {vname} is still used: a reference to the whole of {what} is a borrow of it (§5.2, §9.6)"),
            );
        }
        if let Some((vname, v, via)) = err {
            // An `excl` member's shrink is an excl use judged at its call
            // (effects §3.7).
            if let Some((call, member)) = self.member_call_outside_of(v, Some(root)) {
                let at = self.callee_name_at(call);
                // Through a function value, what the caller's array is.
                let shrunk = if self.frames.last().is_some_and(|f| f.isfunval) {
                    self.var_display(root)
                } else {
                    what.to_string()
                };
                self.error_line(
                    at,
                    format!("cannot call {member}: it shrinks {shrunk} while {vname} is still used, and {vname} may refer into {shrunk} (§9.6)"),
                );
            }
            if let Some(l) = self.ast.vardefs[v].gs_rebind_at
                && super::exprs_fit_bounds::src_before(self.ast.nodes[at].line, l)
            {
                self.error(
                    at,
                    format!("cannot {op} while {vname} is in scope: a reference into it is stored there at {}:{}, which the next iteration reaches (§5.1)", l.line, l.col),
                );
            }
            // (where its name is written)
            let vl = crate::ast::scopes::name_at(self.ast, self.ast.vardefs[v].line, &vname);
            let where_str = format!("{}:{}", vl.line, vl.col);
            let reason = if via {
                "the slice it refers to may point into "
            } else {
                "it may refer into "
            };
            // Through a reference to a merge of arrays, the view is judged
            // against whichever it points at (§9.2).
            let merged = self.lookup_var(what, "", None).is_some_and(|r| {
                self.ast.vardefs[r]
                    .ty
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
                    && self.ast.vardefs[r].ref_prov.roots.alts.len() > 1
            });
            // (Or an array reached through an element read back out of a
            // holder, `tops[0]`, which no variable binds.)
            if merged || what.contains('[') {
                self.error(
                    at,
                    format!("cannot {op} while {vname} is still used: {reason}{what} (§5.2, §9.6)"),
                );
            }
            self.error(
                at,
                format!(
                    "cannot {op} while {vname} (bound at {where_str}) is still used: {reason}{what} (§5.2)"
                ),
            );
        }
    }
}

impl TypeCheck<'_> {
    /// When this frame runs a handler member or a nested function and `v`
    /// lives outside it: the call that is the excl use, and the callee's name.
    pub fn member_call_outside(&self, v: VarDefId) -> Option<(NodeId, String)> {
        self.member_call_outside_of(v, None)
    }

    /// `member_call_outside`, knowing the root shrunk: a function value's
    /// shrink is its call's only if it shrinks the running function's own
    /// storage, which the block reaches through its parameters.
    pub fn member_call_outside_of(
        &self,
        v: VarDefId,
        root: Option<VarDefId>,
    ) -> Option<(NodeId, String)> {
        let f = self.frames.last()?;
        if f.isfunval
            && root.is_some_and(|r| {
                let n = self.frames.len();
                let d = &self.ast.vardefs[r];
                d.ty.is_some() && n >= 2 && d.owner_spec != self.frames[n - 2].spec
            })
        {
            return None;
        }
        // A function value's body runs within its call (§7.6).
        if f.isfunval {
            let n = self.frames.len();
            // Only the running function's own variables: the block's own
            // scope is judged where the block is written.
            if self.depth(Some(v)) > f.scopebase as i32 || n < 2 {
                return None;
            }
            if self.ast.vardefs[v].owner_spec != self.frames[n - 2].spec {
                // A capture of the block's, lent where the block is passed,
                // beside its excl capture (§7.6, §9.6), unless the block may
                // rebind it.
                let lex = usize::try_from(f.lexframe)
                    .ok()
                    .and_then(|i| self.frames.get(i))
                    .and_then(|lf| lf.spec);
                let call = self.frames[n - 2].call?;
                let vname = std::slice::from_ref(&self.ast.vardefs[v].name);
                let NodeKind::Call { trailing, args, .. } = &self.ast.nodes[call].kind else {
                    return None;
                };
                let rebinds = trailing.iter().chain(args).any(|&a| {
                    matches!(self.ast.nodes[a].kind, NodeKind::FunVal { .. })
                        && assigns_to(self.ast, a, vname)
                });
                if lex.is_none() || self.ast.vardefs[v].owner_spec != lex || rebinds {
                    return None;
                }
                return Some((call, self.callee_written(call)));
            }
            let call = f.call.or_else(|| {
                (n >= 2)
                    .then(|| {
                        self.state_of(n - 2)
                            .nodepath
                            .iter()
                            .rev()
                            .map(|e| e.node)
                            .find(|&c| self.calls_function_value(c, n - 2))
                    })
                    .flatten()
            })?;
            return Some((call, self.callee_written(call)));
        }
        let sf = f.sf?;
        // A `with` region's body is its function's own code (effects §3.2).
        if self.depth(Some(v)) > f.scopebase as i32 || self.is_region_fn(Some(sf)) {
            return None;
        }
        let mut call = f.call?;
        // A default written out at a call is that call's (§7.1).
        if let Some(outer) = self.spelled_default_call(call) {
            let name = self.callee_written(outer);
            return Some((outer, name));
        }
        let _ = &mut call;
        let func = &self.ast.functions[sf];
        // A body that names the variable itself shrinks under its own use.
        let vname = &self.ast.vardefs[v].name;
        // A body that names the variable and may rebind it (itself, or
        // through a parameter) shrinks under its own use; otherwise the
        // capture is lent at the call, beside the excl capture (§9.6).
        let mut names: Vec<String> = func.params.iter().map(|p| p.name.clone()).collect();
        names.push(vname.clone());
        if func.body.is_some_and(|b| {
            self.mentions_name(b, vname, &mut Default::default()) && assigns_to(self.ast, b, &names)
        }) {
            return None;
        }
        if !func.qname.starts_with("__honk_op_") {
            // A nested function's capture is lent at its call (§9.7).
            if !func.is_nested {
                return None;
            }
            // Called from a nested function that does not own it either,
            // the call that is the excl use is the outermost such one, made
            // where the variable is (§5.1, §7.5).
            let mut sf = sf;
            for fi in (0..self.frames.len() - 1).rev() {
                let g = &self.frames[fi + 1];
                let outer = &self.frames[fi];
                let (Some(osf), Some(ocall)) = (outer.sf, outer.call) else {
                    break;
                };
                if g.isfunval
                    || outer.isfunval
                    || !self.ast.functions[osf].is_nested
                    || self.depth(Some(v)) > outer.scopebase as i32
                    || self.is_region_fn(Some(osf))
                    || self.ast.functions[osf].qname.starts_with("__honk_op_")
                {
                    break;
                }
                let names = |b: NodeId| self.mentions_name(b, vname, &mut Default::default());
                if self.ast.functions[osf].body.is_some_and(names) {
                    break;
                }
                (sf, call) = (osf, ocall);
            }
            let fname = &self.ast.functions[sf].name;
            let name = fname.split("__with").next().unwrap_or(fname);
            return Some((call, name.to_string()));
        }
        let NodeKind::Call { callee, .. } = &self.ast.nodes[call].kind else {
            return None;
        };
        let (NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. }) =
            &self.ast.nodes[*callee].kind
        else {
            return None;
        };
        // `__honk_op_<capability>_<member>_<n>`, for a member some
        // capability declares; it is named as written (`g::reset`,
        // `Data::zap`).
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let stem = stem.strip_suffix('_').unwrap_or(stem);
        self.ast
            .effects
            .iter()
            .flat_map(|e| e.members.iter())
            .any(|m| stem.ends_with(&format!("_{}", m.name)))
            .then(|| (call, self.callee_written(call)))
    }

    /// The call a default written out there belongs to, if `n` is in one.
    pub fn spelled_default_call(&self, n: NodeId) -> Option<NodeId> {
        let o = crate::clone::origin_of(self.ast, n);
        if let Some(&(_, outer)) = self
            .ast
            .surface
            .spelled_defaults
            .iter()
            .find(|(d, _)| within(self.ast, *d, n) || within(self.ast, *d, o))
        {
            return Some(outer);
        }
        // A copy of the default: the call being checked whose written-out
        // default spans `n`'s position.
        let l = self.ast.nodes[n].line;
        let on_path: Vec<NodeId> = (0..self.frames.len())
            .flat_map(|fi| {
                self.state_of(fi)
                    .nodepath
                    .iter()
                    .map(|e| e.node)
                    .collect::<Vec<_>>()
            })
            .collect();
        let origin = |x: NodeId| crate::clone::origin_of(self.ast, x);
        self.ast
            .surface
            .spelled_defaults
            .iter()
            .find_map(|&(d, outer)| {
                let (s, e) = (self.ast.nodes[d].line, self.ast.nodes[d].end);
                let spans = s.file_idx == l.file_idx
                    && (s.line, s.col) <= (l.line, l.col)
                    && (l.line, l.col) <= (e.line, e.col);
                if !spans {
                    return None;
                }
                // The call, or its copy, being checked.
                on_path
                    .iter()
                    .copied()
                    .find(|&p| p == outer || origin(p) == origin(outer))
            })
    }

    /// Whether `c` calls a function value that frame `fi`'s function takes
    /// as a generic parameter.
    fn calls_function_value(&self, c: NodeId, fi: usize) -> bool {
        let NodeKind::Call { callee, .. } = &self.ast.nodes[c].kind else {
            return false;
        };
        let NodeKind::Ident { name, .. } = &self.ast.nodes[*callee].kind else {
            return false;
        };
        self.frames[fi].sf.is_some_and(|sf| {
            self.ast.functions[sf]
                .generics
                .iter()
                .any(|g| g.name == *name)
        })
    }

    /// A call's callee as the source writes it (`g::reset`).
    pub fn callee_written(&self, call: NodeId) -> String {
        let NodeKind::Call { callee, .. } = &self.ast.nodes[call].kind else {
            return String::new();
        };
        let l = self.ast.nodes[*callee].line;
        let text = self
            .ast
            .sources
            .get(l.file_idx)
            .and_then(|(_, src)| src.lines().nth(l.line.saturating_sub(1)))
            .and_then(|t| t.get(crate::diag::byte_of_col(t, l.col)?..))
            .unwrap_or("");
        text.chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
            .collect()
    }

    /// Where a call's callee as written begins.
    pub fn callee_name_at(&self, call: NodeId) -> crate::diag::Line {
        match &self.ast.nodes[call].kind {
            NodeKind::Call { callee, .. } => self.ast.nodes[*callee].line,
            _ => self.ast.nodes[call].line,
        }
    }

    /// Storage a function shrinks that it does not own (an instance's, an
    /// outer variable's) it takes exclusively through its row or a capture,
    /// disjoint from what its parameters reach (§9.6, effects §3.7): the
    /// caller's call is the excl use.
    pub fn param_beside_instance_storage(&mut self, v: VarDefId, root: VarDefId) -> bool {
        let fi = self.frames.len() - 1;
        self.param_beside_in(v, root, fi)
    }

    /// `param_beside_instance_storage` for the function running in frame `fi`.
    pub fn param_beside_in(&mut self, v: VarDefId, root: VarDefId, fi: usize) -> bool {
        let Some(spec) = self.frames[fi]
            .spec
            .filter(|_| self.frames[fi].sf.is_some())
        else {
            return false;
        };
        let base = self.frames[fi].scopebase as i32;
        let r = &self.ast.vardefs[root];
        let mine = |x: &VarDef| x.owner_spec == Some(spec);
        // An `excl` parameter's target is disjoint from what the others reach:
        // the parameter, or the storage behind it.
        let excl_ty = |t: Option<TypeId>| {
            t.is_some_and(|t| {
                self.ast.types[t].excl && matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            })
        };
        let excl_param = (r.is_param && mine(r) && excl_ty(r.ty))
            || self.ast.fnspecs[spec]
                .params
                .iter()
                .any(|&p| excl_ty(self.ast.vardefs[p].ty) && self.ref_root_of(p) == Some(root));
        let outer = excl_param
            || if r.is_global {
                r.name.starts_with("__i")
            } else {
                !mine(r) && self.depth(Some(root)) <= base
            };
        if !outer {
            return false;
        }
        // A parameter, or the storage behind one.
        let params = &self.ast.fnspecs[spec].params;
        let behind: Vec<VarDefId> = params.iter().filter_map(|&p| self.ref_root_of(p)).collect();
        let own_param = |tc: &Self, x: VarDefId| {
            x != root
                && ((tc.ast.vardefs[x].is_param && mine(&tc.ast.vardefs[x])) || behind.contains(&x))
        };
        let alts = &self.ast.vardefs[v].ref_prov.roots.alts;
        own_param(self, v)
            || (!alts.is_empty()
                && alts.iter().all(|a| {
                    a.root.is_some_and(|x| {
                        ((a.exact || a.projected) && own_param(self, x))
                            // A component of another parameter's storage.
                            || self.ast.vardefs[x]
                                .component_owner
                                .is_some_and(|o| o != root && own_param(self, ultimate_owner(self.ast, o)))
                    })
                }))
    }
}

fn consider_global(tc: &mut TypeCheck, gd: VarDefId, bound: TypeId, arrays: &mut Vec<VarDefId>) {
    if let Some(ty) = tc.ast.vardefs[gd].ty
        && !is_ref_or_slice(&tc.ast.types[ty])
    {
        let loaded = tc.load_type(ty);
        if tc.can_contain(loaded, bound) {
            arrays.push(gd);
        }
    }
}

/// Whether `target` is `n` or inside it.
fn within(ast: &Ast, n: NodeId, target: NodeId) -> bool {
    if n == target {
        return true;
    }
    let mut found = false;
    crate::clone::children(ast, n, |c| found |= within(ast, c, target));
    found
}

/// The variable a component belongs to, through nested components.
fn ultimate_owner(ast: &Ast, mut v: VarDefId) -> VarDefId {
    while let Some(o) = ast.vardefs[v].component_owner {
        v = o;
    }
    v
}

/// Whether `n`, or a function nested in it, assigns a path rooted at one of
/// `names`.
fn assigns_to(ast: &Ast, n: NodeId, names: &[String]) -> bool {
    match &ast.nodes[n].kind {
        NodeKind::Assign { lhs, .. } => {
            let mut b = *lhs;
            while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } = ast.nodes[b].kind {
                b = obj;
            }
            if matches!(&ast.nodes[b].kind, NodeKind::Ident { name, .. } if names.contains(name)) {
                return true;
            }
        }
        NodeKind::FnDecl(f) => {
            return ast.functions[*f]
                .body
                .is_some_and(|b| assigns_to(ast, b, names));
        }
        _ => {}
    }
    let mut found = false;
    crate::clone::children(ast, n, |c| found |= assigns_to(ast, c, names));
    found
}
