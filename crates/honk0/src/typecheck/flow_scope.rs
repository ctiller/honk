use crate::ast::*;
use crate::diag::Line;
use crate::token::TType;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub(super) fn visible_local_types(&self, frame: usize) -> Vec<LocalTypeName> {
        let mut types = self.frames[frame]
            .decl
            .map(|d| self.declsites[d].local_types.clone())
            .unwrap_or_default();
        let base = self.frames[frame].scopebase;
        for bp in self.blockpos.iter().filter(|bp| bp.scopeidx >= base) {
            let NodeKind::Block { stmts, .. } = &self.ast.nodes[bp.block].kind else {
                continue;
            };
            for (i, &node) in stmts.iter().enumerate() {
                let Some(name) = self.local_type_decl_name(node) else {
                    continue;
                };
                let delayed = stmts[..i].iter().any(|&s| {
                    matches!(&self.ast.nodes[s].kind, NodeKind::VarDecl { names, .. }
                        if names.iter().any(|n| n == name))
                });
                if delayed && bp.idx < i {
                    continue;
                }
                // A binding does not hide the type inside its own initializer.
                let hidden_by_value = stmts.iter().enumerate().any(|(j, &s)| {
                    j > i
                        && j < bp.idx
                        && matches!(&self.ast.nodes[s].kind, NodeKind::VarDecl { names, .. }
                            if names.iter().any(|n| n == name))
                });
                if !hidden_by_value {
                    types.push(LocalTypeName {
                        node,
                        name: name.to_string(),
                        depth: bp.scopeidx as i32 + 1,
                    });
                }
            }
        }
        types
    }

    pub fn new_var(
        &mut self,
        name: &str,
        ty: Option<TypeId>,
        l: Line,
        isvar: bool,
        previous: Option<VarDefId>,
    ) -> VarDefId {
        let vd = if let Some(prev) = previous {
            self.reset_local(prev)
        } else {
            self.ast.new_var_def(name.to_string(), l)
        };
        let cur_depth = self.cur_depth();
        let owner_spec = self.frames.last().and_then(|f| f.spec);
        let entry = &mut self.ast.vardefs[vd];
        entry.name = name.to_string();
        entry.ty = ty;
        entry.line = l;
        entry.is_var = isvar;
        entry.depth = cur_depth;
        entry.owner_spec = owner_spec;
        self.vars.push(vd);
        vd
    }

    pub fn lookup_var(
        &mut self,
        name: &str,
        ns: &str,
        use_node: Option<NodeId>,
    ) -> Option<VarDefId> {
        if use_node.is_some_and(|n| self.ast.nodes[n].global_scope) {
            let g = self.ast.lookup_global_in(name, ns, self.std_here())?;
            return self.ast.nodes[g].defs.first().copied();
        }
        let top = self.frames.len() - 1;
        let varbase = self.frames[top].varbase;
        for i in (varbase..self.vars.len()).rev() {
            let v = self.vars[i];
            if self.ast.vardefs[v].name == name {
                // A name means its innermost declaration (§11.1).
                return (!self.frame_fn_hides(v)).then_some(v);
            }
        }
        if self.frame_fn(name).is_some() {
            return None;
        }
        let mut found = None;
        self.for_outer_vars(top, |tc, v| {
            if tc.ast.vardefs[v].name != name {
                return false;
            }
            tc.ast.vardefs[v].captured = true;
            found = Some(v);
            true
        });
        if let Some(f) = found {
            if use_node.is_some() {
                self.note_env_read(f);
            }
            return Some(f);
        }
        if let Some(u) = use_node {
            self.default_scope_name(name, u, false);
        }
        if self.scope_name_kind(name).is_some() {
            return None;
        }
        if let Some(g) = self.ast.lookup_global_in(name, ns, self.std_here())
            && matches!(self.ast.nodes[g].kind, NodeKind::VarDecl { .. })
            && !self.ast.nodes[g].defs.is_empty()
        {
            return Some(self.ast.nodes[g].defs[0]);
        }
        None
    }

    pub fn has_local_fn(&self, name: &str) -> bool {
        self.declsite_fn_names.contains(name)
    }

    pub fn scope_name_kind(&self, name: &str) -> Option<&'static str> {
        let mut fb = None;
        if self.lookup_type_param(name, &mut fb).is_some() || fb.is_some() {
            return Some("type parameter");
        }
        if self.has_local_fn(name) {
            return Some("nested function");
        }
        None
    }

    pub fn default_scope_name(&mut self, name: &str, at: NodeId, fnonly: bool) {
        if name.contains("::") {
            return;
        }
        let mut fi = self.frames.len() as isize - 1;
        while fi >= 0
            && self.frames[fi as usize].decl.is_none()
            && self.frames[fi as usize].defaultfn.is_none()
        {
            fi = self.frames[fi as usize].lexframe;
        }
        if fi < 0 || self.frames[fi as usize].defaultfn.is_none() {
            return;
        }
        let (sf, defaultparam, defaultsite, lexspec) = (
            self.frames[fi as usize].defaultfn.unwrap(),
            self.frames[fi as usize].defaultparam as usize,
            self.frames[fi as usize].defaultsite,
            self.frames[fi as usize].lexspec,
        );

        let sf_pname = self.ast.functions[sf].params[defaultparam].name.clone();
        let sf_qname = self.ast.functions[sf].qname.clone();

        let err = |tc: &mut Self, what: &str| {
            tc.error(at, format!(
                "the default of parameter {sf_pname} of {sf_qname} names {what}, which a default cannot: it names what a top-level declaration can (§7.1)"
            ));
        };

        if !fnonly {
            for p in &self.ast.functions[sf].params {
                if p.name == name {
                    err(self, &format!("parameter {name}"));
                }
            }
        }

        let typeparam = |tc: &mut Self, f: FnId| -> bool {
            for g in &tc.ast.functions[f].generics {
                if g.name != name {
                    continue;
                }
                if let Some(lsp) = lexspec {
                    for (n, _) in &tc.ast.fnspecs[lsp].bindings {
                        if n == name {
                            return true;
                        }
                    }
                }
                err(tc, &format!("function value {name}"));
            }
            false
        };

        if typeparam(self, sf) {
            return;
        }
        if let Some(ds_idx) = defaultsite {
            if !fnonly {
                for &v in &self.declsites[ds_idx].vars {
                    if self.ast.vardefs[v].name == name {
                        err(
                            self,
                            &format!("{name}, a local where {sf_qname} is declared"),
                        );
                    }
                }
            }
            if !DeclSite::named_in(&self.declsites, ds_idx, &self.ast.functions, name).is_empty() {
                err(self, &format!("{name}, a nested function"));
            }
        }
        let mut o = self.ast.functions[sf].outer;
        while let Some(out_sf) = o {
            if typeparam(self, out_sf) {
                return;
            }
            o = self.ast.functions[out_sf].outer;
        }
    }

    pub fn declare_local_fn(&mut self, fd: NodeId) {
        let sf = match self.ast.nodes[fd].kind {
            NodeKind::FnDecl(sf) => sf,
            _ => unreachable!(),
        };
        let params = self.ast.functions[sf].params.clone();
        for p in params {
            if let Some(pty) = p.ty {
                self.const_names_in(pty);
            }
        }
        let rets = self.ast.functions[sf].rets.clone();
        for t in rets {
            self.const_names_in(t);
        }
        let top = self.frames.len() - 1;
        let mut site = DeclSite::default();
        let capture_site = self.handler_capture_site(sf);
        let generics = self.ast.functions[sf].generics.clone();
        site.local_types = self.visible_local_types(top);
        let visible =
            |tc: &Self, v: VarDefId| !generics.iter().any(|g| g.name == tc.ast.vardefs[v].name);
        for i in (self.frames[top].varbase..self.vars.len()).rev() {
            let v = self.vars[i];
            if visible(self, v) {
                site.vars.push(v);
            }
        }
        let n_cur = site.vars.len();
        self.for_outer_vars(top, |tc, v| {
            if visible(tc, v) {
                site.vars.push(v);
            }
            false
        });
        let site_idx = if generics.is_empty()
            && capture_site.is_none()
            && let Some(prev_site) = self.declsites.last()
            && let Some(&(prev_scope, prev_sf)) = self.localfns.last()
            && prev_scope == self.scopes.len() - 1
            && self.ast.functions[prev_sf].generics.is_empty()
            && self.declsiteof.get(&(self.frames[top].lexspec, prev_sf))
                == Some(&(self.declsites.len() - 1))
            && prev_site.vars == site.vars
            && prev_site.local_types == site.local_types
        {
            self.declsites.len() - 1
        } else {
            let mut blk = Vec::new();
            for bp in self.blockpos.iter().rev() {
                if bp.scopeidx < self.frames[top].scopebase {
                    break;
                }
                let stmts = match &self.ast.nodes[bp.block].kind {
                    NodeKind::Block { stmts, .. } => stmts.clone(),
                    _ => unreachable!(),
                };
                let serial = self.scopes[bp.scopeidx].serial;
                let at = (bp.idx as isize).min(stmts.len() as isize - 1);
                // Those declared later are in scope here unless they follow
                // a `let` of their name (§11.1).
                let order = (0..=at).rev().chain(at + 1..stmts.len() as isize);
                for i in order.map(|i| i as usize) {
                    if let NodeKind::FnDecl(dsf) = self.ast.nodes[stmts[i]].kind
                        && (i as isize <= at || !self.late_fn(&stmts, i))
                    {
                        let o = OuterFn {
                            sf: dsf,
                            env: self.frames[top].lexspec,
                            scopeserial: serial,
                            order: i,
                        };
                        site.fns.push(o);
                        blk.push((o, bp.scopeidx as i32 + 1));
                    }
                }
            }
            // The enclosing frame's site is shared, not copied, unless
            // a handler's captures rewrite it (preserve_handler_captures):
            // its functions follow, but for those of a name the generics
            // or this frame's own variables take (shadow_site's rule for
            // functions not declared in this frame's blocks).
            match self.frames[top].decl {
                Some(d) if capture_site.is_none() => {
                    site.parent = Some(d);
                    let mut drop: Vec<String> = generics.iter().map(|g| g.name.clone()).collect();
                    for &v in &site.vars[..n_cur] {
                        drop.push(self.ast.vardefs[v].name.clone());
                    }
                    drop.sort();
                    drop.dedup();
                    site.drop = drop;
                }
                _ => {
                    self.for_outer_fns(top, |_, o| {
                        site.fns.push(o);
                        false
                    });
                }
            }
            let ast = &*self.ast;
            site.fns
                .retain(|o| !generics.iter().any(|g| g.name == ast.functions[o.sf].name));
            self.shadow_site(&mut site, n_cur, &blk);
            if let Some(original) = capture_site {
                self.preserve_handler_captures(original, &mut site);
            }
            let idx = self.declsites.len();
            let sf_name = &self.ast.functions[sf].name;
            if !self.declsite_fn_names.contains(sf_name) {
                self.declsite_fn_names.insert(sf_name.clone());
            }
            for o in &site.fns {
                let n = &self.ast.functions[o.sf].name;
                if !self.declsite_fn_names.contains(n) {
                    self.declsite_fn_names.insert(n.clone());
                }
            }
            site.index_names(&self.ast.functions);
            self.declsites.push(site);
            idx
        };
        let sf_name = &self.ast.functions[sf].name;
        if !self.declsite_fn_names.contains(sf_name) {
            self.declsite_fn_names.insert(sf_name.clone());
        }
        self.declsiteof
            .insert((self.frames[top].lexspec, sf), site_idx);
        let lfn_idx = self.localfns.len();
        let lfn_scope = self.scopes.len() - 1;
        self.localfns.push((lfn_scope, sf));
        self.nested_by_name
            .entry(self.ast.functions[sf].name.clone())
            .or_default()
            .push((lfn_scope, lfn_idx, sf));
        self.localfns_version.set(self.localfns_version.get() + 1);
    }

    /// Whether `sf` is the synthetic function an unwinding `with` region
    /// lowers to (effects §3.2).
    pub fn is_region_fn(&self, sf: Option<FnId>) -> bool {
        sf.is_some_and(|f| self.ast.functions[f].name.starts_with("__region_"))
    }

    /// Frame `i`, or the one a region function's frame `i` runs in: a
    /// region's call is no call written, its locals are its function's,
    /// and it takes its body's type, needing no result declared (effects
    /// §3.2).
    pub fn outside_regions(&self, mut i: usize) -> usize {
        while i > 0 && self.is_region_fn(self.frames[i].sf) {
            i -= 1;
        }
        i
    }

    /// The innermost frame outside every region function: the one a plain
    /// `return` in a region belongs to, as the region is lowered only after
    /// typechecking (effects §3.2).
    pub fn region_owner_frame(&self) -> usize {
        let mut fi = self.frames.len() - 1;
        while fi > 0 && self.is_region_fn(self.frames[fi].sf) {
            fi = usize::try_from(self.frames[fi].lexframe).unwrap_or(fi - 1);
        }
        fi
    }

    pub fn frame_of_spec(&self, sp: Option<FnSpecId>) -> isize {
        let Some(spec) = sp else { return -1 };
        for i in (0..self.frames.len()).rev() {
            let matches = if self.frames[i].isfunval {
                self.frames[i].lexspec == Some(spec)
            } else {
                self.frames[i].spec == Some(spec)
            };
            if matches {
                return i as isize;
            }
        }
        -1
    }

    pub fn lex_frame(&self, mut env: Option<FnSpecId>) -> isize {
        let mut fi = self.frame_of_spec(env);
        while fi < 0 && env.is_some_and(|sp| self.ast.fnspecs[sp].is_fun_val) {
            env = self.ast.fnspecs[env.unwrap()].lex_parent;
            fi = self.frame_of_spec(env);
        }
        fi
    }

    pub fn lex_frame_sf(&self, env: Option<FnSpecId>, sf: FnId) -> isize {
        if env.is_some() {
            self.lex_frame(env)
        } else if self.ast.functions[sf].is_nested {
            0
        } else {
            -1
        }
    }

    pub fn lex_frame_fb(&self, fb: &FnValBind) -> isize {
        if let Some(named) = fb.named {
            self.lex_frame_sf(fb.env, named)
        } else if fb.env.is_some() {
            self.lex_frame(fb.env)
        } else {
            0
        }
    }

    pub fn frame_of_scope(&self, s: usize) -> usize {
        for fi in (1..self.frames.len()).rev() {
            if self.frames[fi].scopebase <= s {
                return fi;
            }
        }
        0
    }

    pub fn names_frame(&self, mut fi: usize, target: usize) -> bool {
        loop {
            if fi == target {
                return true;
            }
            let lf = self.frames[fi].lexframe;
            if lf < 0 {
                return false;
            }
            fi = lf as usize;
        }
    }

    pub fn named_spec(&self, mut env: Option<FnSpecId>) -> Option<FnSpecId> {
        while let Some(sp) = env {
            if !self.ast.fnspecs[sp].is_fun_val {
                return Some(sp);
            }
            env = self.ast.fnspecs[sp].lex_parent;
        }
        env
    }

    pub fn named_frames(&self, fi: isize, spec: Option<FnSpecId>) -> Vec<usize> {
        let mut chain: Vec<usize> = Vec::new();
        let mut add = |mut k: isize| {
            while k >= 0 {
                let ku = k as usize;
                if chain.contains(&ku) {
                    break;
                }
                chain.push(ku);
                if ku == 0 {
                    break;
                }
                k = self.frames[ku].lexframe;
            }
        };
        add(fi);
        let envs = |tc: &Self, sp: Option<FnSpecId>, chain: &mut Vec<usize>| {
            let Some(sp_id) = sp else { return };
            for fv in &tc.ast.fnspecs[sp_id].fn_vals {
                let mut k = tc.lex_frame(fv.1.env);
                while k >= 0 {
                    let ku = k as usize;
                    if chain.contains(&ku) {
                        break;
                    }
                    chain.push(ku);
                    if ku == 0 {
                        break;
                    }
                    k = tc.frames[ku].lexframe;
                }
            }
        };
        envs(self, spec, &mut chain);
        let mut idx = 0;
        while idx < chain.len() {
            let sp = self.frames[chain[idx]].spec;
            envs(self, sp, &mut chain);
            idx += 1;
        }
        if !chain.contains(&0) {
            chain.push(0);
        }
        chain.sort_unstable();
        chain
    }

    pub fn save_flow(&mut self) -> FlowState {
        let mut f = FlowState::default();
        let top = self.frames.len() as isize - 1;
        let spec = self.cur_real_frame().spec;
        self.each_named_var(top, spec, |tc, i| {
            let v = tc.vars[i];
            f.locals.push(FlowEntry {
                index: i,
                var: v,
                state: VarFlow {
                    assigned: tc.ast.vardefs[v].assigned,
                    maybeassigned: tc.ast.vardefs[v].maybe_assigned,
                    narrowed: tc.ast.vardefs[v].narrowed,
                },
            });
        });
        for &v in &self.narrowedglobals {
            if let Some(narr) = self.ast.vardefs[v].narrowed {
                f.globals.push((v, narr));
            }
        }
        f.reachable = self.reachable;
        f.kills = self.cur.kills.clone();
        f
    }

    pub fn restore_flow(&mut self, f: &FlowState) {
        for e in &f.locals {
            if !self.in_scope(e.var, e.index) {
                continue;
            }
            self.ast.vardefs[e.var].assigned = e.state.assigned;
            self.ast.vardefs[e.var].maybe_assigned = e.state.maybeassigned;
            self.ast.vardefs[e.var].narrowed = e.state.narrowed;
        }
        for &v in &self.narrowedglobals {
            self.ast.vardefs[v].narrowed = None;
        }
        for &(v, narrowed) in &f.globals {
            self.ast.vardefs[v].narrowed = Some(narrowed);
        }
        self.reachable = f.reachable;
        self.cur.kills = f.kills.clone();
    }

    pub fn join_flow(&mut self, a: &FlowState, b: &FlowState) -> FlowState {
        let narrow = |an: Option<TypeId>, bn: Option<TypeId>| -> Option<TypeId> {
            if !a.reachable {
                bn
            } else if !b.reachable || (an.is_some() && bn.is_some()) {
                an
            } else {
                None
            }
        };
        let at = |f: &FlowState, p: &mut usize, e: &FlowEntry| -> VarFlow {
            while *p < f.locals.len() && f.locals[*p].index < e.index {
                *p += 1;
            }
            if *p < f.locals.len() && f.locals[*p].index == e.index && f.locals[*p].var == e.var {
                return f.locals[*p].state;
            }
            VarFlow::default()
        };
        let mut joined = self.save_flow();
        let (mut p, mut q) = (0usize, 0usize);
        for e in &mut joined.locals {
            let aa = at(a, &mut p, e);
            let bb = at(b, &mut q, e);
            e.state = VarFlow {
                assigned: (!a.reachable || aa.assigned) && (!b.reachable || bb.assigned),
                maybeassigned: (a.reachable && aa.maybeassigned)
                    || (b.reachable && bb.maybeassigned),
                narrowed: narrow(aa.narrowed, bb.narrowed),
            };
        }
        if !a.reachable {
            joined.globals = b.globals.clone();
        } else if !b.reachable {
            joined.globals = a.globals.clone();
        } else {
            joined.globals.clear();
            for g in &a.globals {
                for h in &b.globals {
                    if h.0 == g.0 {
                        joined.globals.push(*g);
                    }
                }
            }
        }
        if !a.reachable {
            joined.kills = b.kills.clone();
        } else if !b.reachable {
            joined.kills = a.kills.clone();
        } else {
            joined.kills.clear();
            for k in &a.kills {
                for l in &b.kills {
                    if k.container == l.container && k.base == l.base && k.path == l.path {
                        joined.kills.push(Kill {
                            container: k.container,
                            base: k.base,
                            path: k.path.clone(),
                            at: k.at.min(l.at),
                            dirty: match (&k.dirty, &l.dirty) {
                                (None, d) | (d, None) => d.clone(),
                                (Some(x), Some(y)) if x == y => Some(x.clone()),
                                _ => Some("*".to_string()),
                            },
                        });
                    }
                }
            }
        }
        joined.reachable = a.reachable || b.reachable;
        joined
    }

    pub fn same_flow(&mut self, a: &FlowState, b: &FlowState) -> bool {
        if a.reachable != b.reachable
            || a.kills != b.kills
            || a.locals.len() != b.locals.len()
            || a.globals.len() != b.globals.len()
        {
            return false;
        }
        for i in 0..a.locals.len() {
            let (la, lb) = (&a.locals[i], &b.locals[i]);
            if la.index != lb.index
                || la.var != lb.var
                || la.state.assigned != lb.state.assigned
                || la.state.maybeassigned != lb.state.maybeassigned
            {
                return false;
            }
            match (la.state.narrowed, lb.state.narrowed) {
                (Some(na), Some(nb)) if !self.type_eq(na, nb) => return false,
                (Some(_), None) | (None, Some(_)) => return false,
                _ => {}
            }
        }
        for i in 0..a.globals.len() {
            let (ga, gb) = (a.globals[i], b.globals[i]);
            if ga.0 != gb.0 || !self.type_eq(ga.1, gb.1) {
                return false;
            }
        }
        true
    }

    pub fn merge_flow(&mut self, a: &FlowState, b: &FlowState) {
        let joined = self.join_flow(a, b);
        self.restore_flow(&joined);
    }

    pub fn narrow_cond(&mut self, cond: NodeId, sense: bool) {
        match &self.ast.nodes[cond].kind {
            NodeKind::Ident { .. } => {
                let Some(vd) = self.ast.nodes[cond].vdef else {
                    return;
                };
                if let Some(t) = self.ast.vardefs[vd].ty
                    && matches!(self.ast.types[t].kind, TypeKind::Ref { optional: true, .. })
                    && sense
                    && self.ast.vardefs[vd].narrowed.is_none()
                {
                    let line = self.ast.nodes[cond].line;
                    let narr = self.narrowed_ref(t, line);
                    self.set_narrowed(vd, Some(narr));
                }
            }
            NodeKind::Unary {
                op: TType::Not,
                expr,
            } => {
                let child = *expr;
                self.narrow_cond(child, !sense);
            }
            NodeKind::Binary { op, lhs, rhs } => {
                let (op, left, right) = (*op, *lhs, *rhs);
                let right_kills = self.ast.nodes[cond].right_kills.clone();
                if (op == TType::AndAnd && sense) || (op == TType::OrOr && !sense) {
                    self.narrow_cond(left, sense);
                    for v in right_kills {
                        self.ast.vardefs[v].narrowed = None;
                    }
                    self.narrow_cond(right, sense);
                    return;
                }
                if op == TType::Eq || op == TType::Neq {
                    let other = if matches!(self.ast.nodes[left].kind, NodeKind::NullLit) {
                        Some(right)
                    } else if matches!(self.ast.nodes[right].kind, NodeKind::NullLit) {
                        Some(left)
                    } else {
                        None
                    };
                    if let Some(other_node) = other {
                        self.narrow_cond(other_node, if op == TType::Neq { sense } else { !sense });
                    }
                }
            }
            _ => {}
        }
    }

    pub fn note_holder_binding(&mut self, d: VarDefId, v: &Val, at: NodeId) {
        let saved = self.fitnode;
        self.fitnode = Some(at);
        let contents = self.contents_of(v);
        self.record_store(
            d,
            &contents,
            v.prov.byte_view,
            (None, v.holderfrom, None),
            (false, false, false),
        );
        self.fitnode = saved;
    }

    pub fn narrowed_ref(&mut self, t: TypeId, l: Line) -> TypeId {
        let sub = match &self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => *sub,
            _ => unreachable!(),
        };
        let cq = self.ast.types[t].cq;
        let r = self.ast.ref_to(sub, l, false);
        self.ast.types[r].cq = cq;
        r
    }
}
