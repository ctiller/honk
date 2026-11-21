use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::walk::children;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn resolve_grow_conflicts(&mut self) {
        let conflicts = self.growconflicts.clone();
        for gc in conflicts {
            let distinct = |tc: &Self, cr: VarDefId| -> bool {
                let Some(spec) = gc.spec else {
                    return false;
                };
                let mut found = false;
                let n = tc.ast.fnspecs[spec]
                    .params
                    .len()
                    .min(tc.ast.fnspecs[spec].roots.len());
                for i in 0..n {
                    let p_vd = tc.ast.fnspecs[spec].params[i];
                    let p_root = tc.ast.vardefs[p_vd].ref_prov.roots.root(&tc.ast.vardefs);
                    if !tc.projected_from(Some(cr), p_root) {
                        continue;
                    }
                    let ra = &tc.ast.fnspecs[spec].roots[i];
                    if !ra.concrete || !ra.exact {
                        return false;
                    }
                    found = true;
                }
                found
            };
            if !distinct(self, gc.grown) || !distinct(self, gc.built) {
                self.check_item(|tc| {
                    tc.error(gc.at, gc.msg.clone());
                });
            }
        }
    }

    pub fn settle_param_root_exactness(&mut self) {
        for spec_id in 0..self.ast.fnspecs.len() {
            let n = self.ast.fnspecs[spec_id]
                .params
                .len()
                .min(self.ast.fnspecs[spec_id].arg_types.len());
            for i in 0..n {
                let t = self.ast.fnspecs[spec_id].arg_types[i];
                if !self.ast.types[t].is_ref_or_slice() {
                    continue;
                }
                if !self.ast.fnspecs[spec_id].roots[i].exact {
                    let p_vd = self.ast.fnspecs[spec_id].params[i];
                    self.ast.vardefs[p_vd].ref_prov.roots.weaken();
                }
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            for spec_id in 0..self.ast.fnspecs.len() {
                let n_roots = self.ast.fnspecs[spec_id].roots.len();
                for r_idx in 0..n_roots {
                    if !self.ast.fnspecs[spec_id].roots[r_idx].concrete {
                        continue;
                    }
                    let via = self.ast.fnspecs[spec_id].roots[r_idx].via.clone();
                    for (p, j) in via {
                        if j >= self.ast.fnspecs[p].roots.len()
                            || !self.ast.fnspecs[p].roots[j].concrete
                            || !self.ast.fnspecs[p].roots[j].exact
                        {
                            self.ast.fnspecs[spec_id].roots[r_idx].concrete = false;
                            changed = true;
                            break;
                        }
                    }
                }
            }
        }
    }

    /// The functions no call from `main` reached, in call-graph order
    /// (§7.9): first those no other unreached function names, so each one's
    /// callees are checked on the call paths that lead to them; then the rest
    /// (cycles no root reaches) in declaration order.
    pub fn unreached_order(&self) -> Vec<FnId> {
        // A default's function runs only where its default recurs (§7.1).
        let thunks: HashSet<FnId> = self.ast.surface.default_thunks.values().copied().collect();
        let unreached: Vec<FnId> = (0..self.ast.functions.len())
            .filter(|&sf| self.ast.functions[sf].specs.is_empty() && !thunks.contains(&sf))
            .collect();
        let mut named: HashSet<&str> = HashSet::new();
        for &sf in &unreached {
            let f = &self.ast.functions[sf];
            if let Some(body) = f.body {
                self.names_in(body, &f.name, &mut named);
            }
        }
        let (roots, rest): (Vec<FnId>, Vec<FnId>) = unreached
            .into_iter()
            .partition(|&sf| !named.contains(self.ast.functions[sf].name.as_str()));
        roots.into_iter().chain(rest).collect()
    }

    /// The names `n` mentions as identifiers or members, other than `own`.
    fn names_in<'s>(&'s self, n: NodeId, own: &str, out: &mut HashSet<&'s str>) {
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } if name != own => {
                out.insert(name);
            }
            NodeKind::FnDecl(sf) => {
                if let Some(body) = self.ast.functions[*sf].body {
                    self.names_in(body, own, out);
                }
                return;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.names_in(c, own, out);
        }
    }

    pub fn check_unreached(&mut self, sf: FnId) {
        let f = &self.ast.functions[sf];
        if !f.specs.is_empty() || f.is_thread || f.is_nested || f.broken_sig || f.is_generic() {
            return;
        }
        let mut names = HashSet::new();
        names.insert(f.name.clone());
        let mut foreign = false;
        if let Some(body) = f.body {
            self.scan_foreign_from(body, &mut names, &mut foreign);
        }
        // A `return … from` a function around none of it is checked for its
        // values alone (§7.1); unreached code is not emitted.
        self.foreign_returns = foreign;
        let spec = self.ast.new_fn_spec(sf);
        let params = self.ast.functions[sf].params.clone();
        for p in params {
            let st = self.subst(p.ty.unwrap());
            self.ast.fnspecs[spec].arg_types.push(st);
        }
        self.check_standalone(spec, false);
        self.foreign_returns = false;
    }

    /// Each nested function block `b` declares that no call has checked
    /// and nothing else in `b` names (a call there may be checked later),
    /// checked as if called at the block's end (§7.1): its errors are reported, and what it records of
    /// globals (an instance's storage, effects §3.7) is kept, but the
    /// enclosing body's flow is not changed, nor does it count as called.
    /// The copies effect lowering makes are their originals'.
    pub fn check_uncalled_nested(&mut self, b: NodeId) {
        let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[b].kind else {
            return;
        };
        let stmts: Vec<NodeId> = stmts.iter().copied().chain(*tail).collect();
        let candidate = |tc: &Self, s: NodeId| match tc.ast.nodes[s].kind {
            NodeKind::FnDecl(sf) => {
                let f = &tc.ast.functions[sf];
                let skip =
                    f.is_generic() || f.broken_sig || f.body.is_none() || f.name.contains("__with");
                (!skip).then_some(sf)
            }
            _ => None,
        };
        let fns: Vec<FnId> = stmts.iter().filter_map(|&s| candidate(self, s)).collect();
        if fns.is_empty() {
            return;
        }
        // What the block names, but for a function's own body naming it: a
        // call there checks a function, though maybe after the block.
        let mut named = HashSet::new();
        for &s in &stmts {
            let own = match self.ast.nodes[s].kind {
                NodeKind::FnDecl(sf) => self.ast.functions[sf].name.as_str(),
                _ => "",
            };
            self.names_in(s, own, &mut named);
        }
        let named: HashSet<String> = named.into_iter().map(str::to_string).collect();
        let env = self.frames.last().and_then(|f| f.lexspec);
        for sf in fns {
            if named.contains(&self.ast.functions[sf].name) || self.body_checked(sf) {
                continue;
            }
            let (cur, reachable) = (self.cur.clone(), self.reachable);
            // No call path holds this check: a `return … from` a function
            // around none of it is checked for its values alone.
            let outer_foreign = std::mem::replace(&mut self.foreign_returns, true);
            let base = self.ast.fnspecs.len();
            let spec = self.ast.new_fn_spec(sf);
            self.ast.fnspecs[spec].lex_parent = env;
            for p in self.ast.functions[sf].params.clone() {
                let t = self.subst(p.ty.unwrap());
                self.ast.fnspecs[spec].arg_types.push(t);
            }
            self.check_standalone(spec, true);
            // No later call reuses what this check made.
            for f in &mut self.ast.functions {
                f.specs.retain(|&sp| sp < base);
            }
            (self.cur, self.reachable) = (cur, reachable);
            self.foreign_returns = outer_foreign;
        }
    }

    /// `spec` checked with arguments of its parameters' types: rooted at
    /// globals of their own, or, for a `nested` function, at locals of its
    /// caller made where the check is.
    pub fn check_standalone(&mut self, spec: FnSpecId, nested: bool) {
        let (depth, owner) = (self.cur_depth(), self.frames.last().and_then(|f| f.spec));
        let sf = self.ast.fnspecs[spec].sf;
        let sf_line = self.ast.functions[sf].line;
        let sf_is_rec = self.ast.functions[sf].is_rec;
        let params = self.ast.functions[sf].params.clone();
        let mut args = vec![Val::default(); params.len()];
        let mut classes = 0i32;
        let mut poolclasses: HashMap<VarDefId, i32> = HashMap::new();

        for (i, p) in params.iter().enumerate() {
            let t = self.ast.fnspecs[spec].arg_types[i];
            self.validate_type(t, sf_line, ValidPos::Param as i32);
            let mut ra = RootArg::default();
            let noview = RootArg {
                cls: -1,
                ..Default::default()
            };
            let is_ros = self.ast.types[t].is_ref_or_slice();
            let holder = !is_ros && self.holds_plain_ref(t);

            let pool_opt = if let TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } = self.ast.types[t].kind
            {
                let mut found: Option<VarDefId> = None;
                let mut ambig = false;
                let pglobals: Vec<VarDefId> = self.poolglobals.iter().copied().collect();
                for g in pglobals {
                    if let Some(gt) = self.ast.vardefs[g].ty
                        && self.ast.types[gt].is_array_kind(ArrayKind::Grow)
                        && let TypeKind::Array { sub: gsub, .. } = self.ast.types[gt].kind
                        && self.type_eq(gsub, sub)
                    {
                        if found.is_some() {
                            ambig = true;
                            break;
                        }
                        found = Some(g);
                    }
                }
                if !ambig {
                    let powners: Vec<VarDefId> = self.poolowners.iter().copied().collect();
                    for g in powners {
                        if let Some(gt) = self.ast.vardefs[g].ty
                            && self.type_eq(gt, sub)
                        {
                            if found.is_some() {
                                ambig = true;
                                break;
                            }
                            found = Some(g);
                        }
                    }
                }
                if ambig { None } else { found }
            } else {
                None
            };

            if let Some(pool) = pool_opt {
                let cls = *poolclasses.entry(pool).or_insert_with(|| {
                    classes += 1;
                    classes
                });
                ra.cls = cls;
                ra.concrete = true;
                ra.writable = true;
                ra.pools = vec![pool];
                let mut elems = Vec::new();
                let mut open = Vec::new();
                self.array_elems_reached(t, &mut elems, &mut open);
                for e in elems {
                    if self.one_array_of(pool, e) {
                        ra.one_array.push(e);
                    }
                }
                args[i].set(Some(pool), true, None, false);
                self.ast.fnspecs[spec].roots.push(ra);
                self.ast.fnspecs[spec].views.push(noview);
                continue;
            }
            if is_ros || holder {
                classes += 1;
                ra.cls = classes;
                ra.concrete = true;
                let g = self.ast.new_var_def(p.name.clone(), Line::default());
                self.ast.vardefs[g].is_global = !nested;
                if nested {
                    self.ast.vardefs[g].depth = depth;
                    self.ast.vardefs[g].owner_spec = owner;
                    ra.depth = depth;
                }
                args[i].set(Some(g), true, None, false);
            }
            if is_ros {
                ra.writable = true;
                if self.ast.types[t].carries_pool(&self.ast.types)
                    && let TypeKind::Ref { sub, .. } = self.ast.types[t].kind
                    && let TypeKind::Array { sub: elem_sub, .. } = self.ast.types[sub].kind
                    && self.class_of(elem_sub) == SizeClass::Fixed
                {
                    ra.reusable = RU_SLOTS | RU_SLICES;
                }
                if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
                    let mut elems = Vec::new();
                    let mut open = Vec::new();
                    self.array_elems_reached(t, &mut elems, &mut open);
                    let loaded_sub = self.load_type(sub);
                    for e in elems {
                        if self.elem_array_places(loaded_sub, e) == 1 {
                            ra.one_array.push(e);
                        }
                    }
                }
            } else if holder {
                ra.held_exact = !sf_is_rec;
            }
            self.ast.fnspecs[spec].roots.push(ra);
            self.ast.fnspecs[spec].views.push(noview);
        }
        self.ast.functions[sf].specs.push(spec);
        self.check_spec_body(spec, Some(&mut args), sf_line, None);
    }

    /// A checked handler copy checks the source body too; its unbound
    /// operations must not be checked again outside that handler.
    fn body_checked(&self, sf: FnId) -> bool {
        self.ast.fnspecs.iter().any(|sp| {
            let mut f = sp.sf;
            loop {
                if f == sf {
                    return true;
                }
                let Some(original) = self.ast.functions[f].handled_original else {
                    return false;
                };
                f = original;
            }
        })
    }

    pub fn scan_foreign_from(&self, n: NodeId, names: &mut HashSet<String>, foreign: &mut bool) {
        if *foreign {
            return;
        }
        match &self.ast.nodes[n].kind {
            NodeKind::Return { from, .. } => {
                if !from.is_empty() && !names.contains(from) {
                    *foreign = true;
                }
            }
            NodeKind::FnDecl(sf) => {
                names.insert(self.ast.functions[*sf].name.clone());
                if let Some(body) = self.ast.functions[*sf].body {
                    self.scan_foreign_from(body, names, foreign);
                }
                return;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.scan_foreign_from(c, names, foreign);
        }
    }
}

impl<'a> TypeCheck<'a> {
    /// A non-generic function's parameter defaults, each checked against its
    /// parameter's type at the declaration, whether or not a call omits it
    /// (§7.1). Run after the calls, so a call leaving a parameter out reports
    /// its default there first. A default that calls or constructs is held to
    /// its parameter's type alone here: what it calls may need a call's
    /// context (a handler), so its other errors are the calls'. A capability
    /// member it calls is typed by its declaration; its effects are the
    /// omitting calls' (§7.1).
    /// The unreached functions' checks end before it, so no `return … from`
    /// is taken as foreign any more.
    pub fn check_decl_defaults(&mut self) {
        self.foreign_returns = false;
        if !self.ast.diagnostics.is_empty() {
            return;
        }
        for sf in 0..self.ast.functions.len() {
            let f = &self.ast.functions[sf];
            if f.is_nested || f.is_generic() || f.broken_sig {
                continue;
            }
            let params = f.params.clone();
            for (i, p) in params.iter().enumerate() {
                let (Some(def), Some(pty)) = (p.default_val, p.ty) else {
                    continue;
                };
                let cp = self.checkpoint();
                self.check_root(|tc| tc.check_decl_default(sf, i, def, pty), true);
                self.restore_checkpoint(cp);
            }
        }
    }

    fn check_decl_default(&mut self, sf: FnId, i: usize, def: NodeId, pty: TypeId) {
        let pt = self.subst(pty);
        let mi = MatchInfo {
            sf: Some(sf),
            tier: 0,
            bindings: Vec::new(),
            fnvals: Vec::new(),
            paramtypes: Vec::new(),
            litparams: Vec::new(),
            env: None,
            nwritten: 0,
        };
        let env = self.param_default_env(&mi);
        let d = crate::clone::clone_node(self.ast, def, &mut None);
        let call_free = self.call_free(def);
        self.in_param_default(d, &mi, env, i, |tc| {
            tc.frames.last_mut().unwrap().decldefault = true;
            let mut v = Val::default();
            let checked = if call_free {
                v = tc.check_v(d, Some(pt));
                true
            } else {
                tc.check_root(|tc| v = tc.check_v(d, Some(pt)), false)
            };
            if checked {
                tc.must_fit(&mut v, d, pt);
            }
        });
    }

    /// A capability member called in a parameter default checked at its
    /// declaration (§7.1), where no handler is installed: typed by the
    /// member's declaration, its effects left to the calls omitting the
    /// argument. None where that does not apply (or the capability or member
    /// is generic, which only a handler instantiates).
    pub(super) fn decl_default_member(&mut self, c: NodeId, name: &str, ns: &str) -> Option<Val> {
        let in_decl = self
            .frames
            .iter()
            .rev()
            .find(|fr| fr.isdefault || !fr.isfunval)
            .is_some_and(|fr| fr.decldefault);
        if !in_decl {
            return None;
        }
        let (leaf, q_ns, qualified) = split_name(name, ns);
        if !qualified || q_ns.is_empty() {
            return None;
        }
        let local = (!ns.is_empty() && !name.starts_with("::") && !q_ns.contains("::"))
            .then(|| Ast::qualified_name(ns, q_ns));
        let find = |q: &str| self.ast.effects.iter().position(|e| e.qname == q);
        let e = local
            .as_deref()
            .and_then(find)
            .or_else(|| find(&crate::lower_effects::effect_qname(self.ast, q_ns, "")))?;
        if !self.ast.effects[e].generics.is_empty() {
            return None;
        }
        let m = self.ast.effects[e]
            .members
            .iter()
            .find(|m| m.name == leaf)?
            .clone();
        let (
            NodeKind::Call {
                args,
                trailing: None,
                ..
            },
            [ret],
        ) = (&self.ast.nodes[c].kind, &m.rets[..])
        else {
            return None;
        };
        if !m.generics.is_empty()
            || args.len() != m.params.len()
            || m.params.iter().any(|p| p.ty.is_none())
        {
            return None;
        }
        for (&a, p) in args.clone().iter().zip(&m.params) {
            let pt = self.subst(p.ty.unwrap());
            let mut v = self.check_v(a, Some(pt));
            self.must_fit(&mut v, a, pt);
        }
        let ty = self.subst(*ret);
        Some(Val {
            ty: Some(ty),
            ..Default::default()
        })
    }

    /// Whether `n` is built of literals, names and operators alone.
    fn call_free(&self, n: NodeId) -> bool {
        let simple = matches!(
            self.ast.nodes[n].kind,
            NodeKind::IntLit { .. }
                | NodeKind::FltLit { .. }
                | NodeKind::StrLit { .. }
                | NodeKind::BoolLit(_)
                | NodeKind::NullLit
                | NodeKind::Ident { .. }
                | NodeKind::Unary { .. }
                | NodeKind::Binary { .. }
                | NodeKind::AsCast { .. }
                | NodeKind::Dot { .. }
                | NodeKind::Index { .. }
                | NodeKind::ArrayLit { .. }
        );
        if !simple {
            return false;
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        kids.into_iter().all(|c| self.call_free(c))
    }
}
