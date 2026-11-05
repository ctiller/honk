use std::collections::{BTreeSet, HashMap};

use crate::ast::*;
use crate::token::TType;

use super::state::*;

type VList = Vec<VarDefId>;
type FList = Vec<FieldPath>;
type BMap = HashMap<VarDefId, VarDefId>;
type UMap = HashMap<FnSpecId, i32>;
type ISet = BTreeSet<i32>;
type VSet = BTreeSet<VarDefId>;
type OptN = Option<NodeId>;

macro_rules! clear_fields {
    ($self:expr => $($f:ident)*) => {
        $($self.$f.clear();)*
    };
}

fn vbase(id: i32, g: i32) -> Base {
    Base {
        kind: BaseKind::Var,
        id,
        g,
    }
}

fn mk_fact(l: Base, r: Base, c: i64) -> Fact {
    Fact { l, r, c }
}

fn phi_var(id: i32, g: i32, a: Base, b: Base) -> Phi {
    let ok = |x| Term {
        ok: true,
        b: x,
        off: 0,
    };
    Phi {
        p: vbase(id, g),
        ta: ok(a),
        tb: ok(b),
    }
}

fn lin_eq(l: &Lin, k: &Lin) -> bool {
    l.tmp == k.tmp && l.x.b == k.x.b && l.x.off == k.x.off
}

fn is_struct_eq(ast: &Ast, a: TypeId, b: TypeId) -> bool {
    matches!((&ast.types[a].kind, &ast.types[b].kind), (TypeKind::Struct { st: s1, inst: i1, .. }, TypeKind::Struct { st: s2, inst: i2, .. }) if s1 == s2 && i1 == i2)
}

fn field_path_type(ast: &Ast, mut st: Option<TypeId>, path: &[usize]) -> Option<TypeId> {
    for &f in path {
        let t = &ast.types[st?];
        st = match t.kind {
            TypeKind::Struct { st: s, inst, .. } => match inst {
                None => ast.structs[s].fields.get(f)?.ty,
                Some(i) => *ast.structinsts[i].ftypes.get(f)?,
            },
            _ => return None,
        };
    }
    st
}

fn is_ref_non_fixed(ast: &Ast, ty: Option<TypeId>) -> bool {
    let Some(s) = ty.and_then(|t| ast.types[t].ref_sub()) else {
        return false;
    };
    ast.types[s].array_sub().is_some() && !ast.types[s].is_array_kind(ArrayKind::Fixed)
}

fn ref_target_struct(ast: &Ast, ty: Option<TypeId>) -> Option<TypeId> {
    let t = &ast.types[ty?];
    if !t.is_optional() { t.ref_sub() } else { None }
}

fn resolve_bound(bnd: &BMap, mut root: VarDefId) -> VarDefId {
    for _ in 0..16 {
        match bnd.get(&root) {
            Some(&t) => root = t,
            None => break,
        }
    }
    root
}

fn add_extra_facts(facts: &mut Vec<Fact>, to: &[Base], phis: &[Phi], fa: &[i64], fb: &[i64]) {
    let mut extra = Vec::new();
    let mut j = 0;
    for ph in phis {
        for &tb in to {
            for dir in 0..2 {
                let (ca, cb) = (fa[j + dir], fb[j + dir]);
                if tb != ph.p && Bce::small_off(ca) && Bce::small_off(cb) {
                    let (l, r) = if dir != 0 { (tb, ph.p) } else { (ph.p, tb) };
                    let m = ca.max(cb);
                    match facts.iter_mut().find(|h| h.l == l && h.r == r) {
                        Some(h) => h.c = h.c.min(m),
                        None => extra.push(mk_fact(l, r, m)),
                    }
                }
            }
            j += 2;
        }
    }
    extra.truncate(Bce::MAX_FACTS.saturating_sub(facts.len()));
    facts.splice(0..0, extra);
}

fn field_path_root(bce: &Bce, mut cur: NodeId, path: &mut Vec<usize>) -> Option<VarDefId> {
    let id_v = |c: NodeId| match bce.ast.nodes[c].kind {
        NodeKind::Ident { .. } => bce.ast.nodes[c].vdef,
        _ => None,
    };
    while let NodeKind::Dot { obj, .. } = bce.ast.nodes[cur].kind {
        let (ot, f) = (bce.ast.nodes[obj].expr_type?, bce.ast.nodes[cur].field_idx);
        if f < 0 || Bce::reads_stored_ref(bce.ast, cur) {
            return None;
        }
        path.push(f as usize);
        cur = obj;
        match bce.ast.types[ot].kind {
            TypeKind::Ref { .. } => return id_v(cur),
            TypeKind::Struct { .. } => {}
            _ => return None,
        }
    }
    id_v(cur)
}

fn implied_dists(bce: &mut Bce, f: &Flow, phis: &[Phi], to: &[Base], first: bool) -> Vec<i64> {
    let mut scratch = f.clone();
    std::mem::swap(&mut bce.flow, &mut scratch);
    for ph in phis {
        let t = if first { ph.ta } else { ph.tb };
        if t.b != ph.p || t.off != 0 {
            let back = mk_fact(t.b, ph.p, Bce::sat_sub(0, t.off));
            bce.flow.facts.extend([mk_fact(ph.p, t.b, t.off), back]);
        }
    }
    let mut out = Vec::with_capacity(phis.len() * to.len() * 2);
    for ph in phis {
        let u = bce.dists_from(ph.p, to, false);
        let d = bce.dists_from(ph.p, to, true);
        (0..to.len()).for_each(|k| out.extend([u[k], d[k]]));
    }
    std::mem::swap(&mut bce.flow, &mut scratch);
    out
}

fn field_place(bce: &mut Bce, fp: &FieldPath) -> i32 {
    let Some(rt) = bce.ast.vardefs[fp.0].ty else {
        return -1;
    };
    let is_ref = bce.ast.types[rt].ref_sub();
    let mut p = is_ref.map_or_else(Vec::new, |_| vec![-1]);
    p.extend(fp.1.iter().map(|&i| i as i32));
    let sub = is_ref.or(Some(rt));
    field_path_type(bce.ast, sub, &fp.1).map_or(-1, |t| bce.place_for(fp.0, &p, Some(t), false))
}

fn get_single_let(ast: &Ast, n: NodeId) -> Option<(VarDefId, NodeId)> {
    match &ast.nodes[n].kind {
        NodeKind::VarDecl { is_var, inits, .. } => {
            let defs = &ast.nodes[n].defs;
            (!is_var && defs.len() == 1 && inits.len() == 1).then(|| (defs[0], inits[0]))
        }
        _ => None,
    }
}

impl<'a> Bce<'a> {
    pub fn mark(&mut self, n: NodeId) {
        self.bce_mark(n);
    }

    pub fn walk_lval_parts(&mut self, n: NodeId) {
        if let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
            self.walk(obj);
        } else if !matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) {
            self.walk(n);
        }
    }

    pub fn has_jumps(&self, n: NodeId, mut brk: bool, cont: bool) -> bool {
        match &self.ast.nodes[n].kind {
            NodeKind::Break(_) if brk => return true,
            NodeKind::Continue if cont => return true,
            NodeKind::While { .. } | NodeKind::LoopExpr { .. } | NodeKind::ForLoop { .. } => {
                return false;
            }
            NodeKind::EarlyBlock(_) => brk = false,
            _ => {}
        }
        let mut found = false;
        (brk || cont) && {
            crate::clone::walk::run_children(self.ast, n, |c| {
                found |= self.has_jumps(c, brk, cont)
            });
            found
        }
    }

    pub fn has_breaks(&self, n: NodeId) -> bool {
        self.has_jumps(n, true, false)
    }
    pub fn has_iteration_jumps(&self, n: NodeId) -> bool {
        self.has_jumps(n, true, true)
    }
    pub fn summarize_into(&mut self, n: NodeId, out: &mut ISet) {
        self.with_kills_scope(Some(out), None, None, None, |b| b.walk(n));
    }

    pub fn ref_indexed(&self, n: NodeId, out: &mut VList) {
        if let NodeKind::Index { obj, .. } = self.ast.nodes[n].kind
            && let Some(v) = self.ast.nodes[obj].vdef
            && is_ref_non_fixed(self.ast, self.ast.vardefs[v].ty)
            && !out.contains(&v)
        {
            out.push(v);
        }
        crate::clone::walk::run_children(self.ast, n, |ch| self.ref_indexed(ch, out));
    }

    pub fn bound_refs(&self, n: NodeId, out: &mut BMap) {
        if let Some((d, init)) = get_single_let(self.ast, n) {
            let expr = match &self.ast.nodes[init].kind {
                NodeKind::Unary { op, expr, .. } if *op == TType::BitAnd => *expr,
                _ => init,
            };
            if let Some(v) = self.ast.nodes[expr].vdef {
                let a = ref_target_struct(self.ast, self.ast.vardefs[d].ty);
                let vt = self.ast.vardefs[v].ty;
                let b = vt.and_then(|t| self.ast.types[t].ref_sub().or(Some(t)));
                if let (Some(at), Some(bt)) = (a, b)
                    && v != d
                    && is_struct_eq(self.ast, at, bt)
                {
                    out.insert(d, v);
                }
            }
        }
        crate::clone::walk::run_children(self.ast, n, |ch| self.bound_refs(ch, out));
    }

    pub fn field_indexed(&self, n: NodeId, bnd: &BMap, out: &mut FList) {
        if let NodeKind::Index { obj, .. } = self.ast.nodes[n].kind {
            let ft = (self.ast.nodes[obj].field_idx >= 0)
                .then(|| Self::field_type_of(self.ast, obj))
                .flatten();
            let grow = ft.is_some_and(|t| {
                let ty = &self.ast.types[t];
                ty.is_array_kind(ArrayKind::Grow) || ty.is_array_kind(ArrayKind::GrowShrink)
            });
            if grow {
                let mut path = Vec::new();
                if let Some(root) = field_path_root(self, obj, &mut path) {
                    path.reverse();
                    let fp = (resolve_bound(bnd, root), path);
                    if !out.contains(&fp) {
                        out.push(fp);
                    }
                }
            }
        }
        crate::clone::walk::run_children(self.ast, n, |ch| self.field_indexed(ch, bnd, out));
    }

    pub fn loop_view_refs(&mut self, body: NodeId, c: OptN, out: &mut VList, fout: &mut FList) {
        out.clear();
        fout.clear();
        if self.mode != Mode::Judge {
            return;
        }
        let (mut vars, mut bound, mut fields) = (Vec::new(), HashMap::new(), Vec::new());
        for n in std::iter::once(body).chain(c) {
            self.ref_indexed(n, &mut vars);
            self.bound_refs(n, &mut bound);
        }
        std::iter::once(body)
            .chain(c)
            .for_each(|n| self.field_indexed(n, &bound, &mut fields));
        let named: Vec<_> = vars
            .into_iter()
            .filter_map(|v| {
                let pid = self.place_of_var(Some(v));
                (pid >= 0).then_some((v, pid))
            })
            .collect();
        let fnamed: Vec<_> = fields
            .into_iter()
            .filter_map(|fp| {
                let pid = field_place(self, &fp);
                (pid >= 0).then_some((fp, pid))
            })
            .collect();
        if named.is_empty() && fnamed.is_empty() {
            return;
        }
        let mut kills = BTreeSet::new();
        for n in std::iter::once(body).chain(c) {
            self.summarize_into(n, &mut kills);
        }
        for (v, pid) in named {
            (!kills.contains(&pid)).then(|| out.push(v));
        }
        for (fp, pid) in fnamed {
            (!kills.contains(&pid)).then(|| fout.push(fp));
        }
    }

    pub fn declared_in(&self, n: NodeId, out: &mut VSet) {
        let nd = &self.ast.nodes[n];
        match &nd.kind {
            NodeKind::VarDecl { .. } => out.extend(&nd.defs),
            NodeKind::ForLoop { .. } => out.extend(nd.vdef.into_iter().chain(nd.idx_def)),
            NodeKind::MatchExpr { arms, .. } => out.extend(arms.iter().filter_map(|a| a.binder)),
            NodeKind::Call { .. } => {
                nd.call_info.iter().for_each(|c| out.extend(&c.fv_params));
            }
            _ => {}
        }
        crate::clone::walk::run_children(self.ast, n, |ch| self.declared_in(ch, out));
    }

    pub fn has_kill_effects(&mut self, n: NodeId) -> bool {
        let mut fresh = BTreeSet::new();
        self.declared_in(n, &mut fresh);
        let saved = self.fresh_vars.replace(fresh);
        let mut bump = false;
        self.with_kills_scope(None, None, None, None, |b| {
            b.walk(n);
            bump = b.any_bump;
        });
        self.fresh_vars = saved;
        bump
    }

    pub fn strip_kills(&mut self, n: NodeId) {
        let saved = self.mode;
        self.mode = Mode::Kills;
        self.walk(n);
        self.mode = saved;
    }

    pub fn meet(&mut self, a: &Flow, b: &Flow, vals: &[Phi]) -> Flow {
        let mut r = Flow {
            vgen: Gens::max(&a.vgen, &b.vgen),
            pgen: Gens::max(&a.pgen, &b.pgen),
            ..Default::default()
        };
        r.le_stated = a.le_stated.clone();
        r.le_stated.retain(|s| b.le_stated.contains(s));
        for f in &a.facts {
            if let Some(g) = b.facts.iter().find(|g| f.l == g.l && f.r == g.r) {
                r.facts.push(mk_fact(f.l, f.r, f.c.max(g.c)));
            }
        }
        for l in &a.lins {
            if let Some(k) = b.lins.iter().find(|k| lin_eq(l, k)) {
                let mut lx = *l;
                lx.exact &= k.exact;
                r.lins.push(lx);
            }
        }
        if self.mode == Mode::Kills {
            return r;
        }

        let named = |f: &Flow, x: Base| {
            x.kind == BaseKind::Zero || f.facts.iter().any(|g| g.l == x || g.r == x)
        };
        let mut phis: Vec<Phi> = vals
            .iter()
            .copied()
            .filter(|v| named(a, v.ta.b) && named(b, v.tb.b))
            .collect();
        for g in &r.vgen.gens {
            let (ga, gb) = (vbase(g.id, a.vgen.get(g.id)), vbase(g.id, b.vgen.get(g.id)));
            let is_int = self
                .var_of
                .get(g.id as usize)
                .is_some_and(|&v| Self::int_base_var(self.ast, Some(v)));
            if ga.g != gb.g && is_int && named(a, ga) && named(b, gb) {
                phis.push(phi_var(g.id, g.g, ga, gb));
            }
        }
        if phis.is_empty() {
            return r;
        }

        let current = |x: Base| match x.kind {
            BaseKind::Zero => true,
            BaseKind::Len => x.g == r.pgen.get(x.id),
            BaseKind::Var => x.g == r.vgen.get(x.id),
            _ => false,
        };
        let mut to = vec![Self::zero()];
        let mut add_to = |b| (!to.contains(&b)).then(|| to.push(b));
        for b in a.facts.iter().chain(&b.facts).flat_map(|f| [f.l, f.r]) {
            current(b).then(|| add_to(b));
        }
        for ph in &phis {
            add_to(ph.p);
        }

        let fa = implied_dists(self, a, &phis, &to, true);
        let fb = implied_dists(self, b, &phis, &to, false);
        add_extra_facts(&mut r.facts, &to, &phis, &fa, &fb);
        r
    }

    pub fn reset_body(&mut self) {
        self.flow = Flow::default();
        clear_fields!(self => places place_ids addrof int_vars wdecl wbad wkinds rel_pids derived effectful_terms cands ge0 le_len rebound mono own_vars class_params own_classes);
    }

    pub fn setup_spec(&mut self, sp: FnSpecId) {
        self.reset_body();
        let params = self.ast.fnspecs[sp].params.clone();
        let class_roots = self.ast.fnspecs[sp].class_roots.clone();
        let body = self.ast.fnspecs[sp].body;
        for (j, &p) in params.iter().enumerate() {
            self.own_vars.insert(p);
            let vd = &self.ast.vardefs[p];
            if vd.ty.is_some_and(|t| self.ast.types[t].is_ref_or_slice())
                && let Some(rv) = vd.ref_prov.root(&self.ast.vardefs)
            {
                self.class_params.entry(rv).or_default().push(j as i32);
            }
        }
        self.own_classes.extend(&class_roots);
        self.index_places();
        if let Some(b) = body {
            self.mark(b);
        }
    }

    fn walk_body_mode(&mut self, body: NodeId, sp: FnSpecId, mode: Mode) {
        self.mode = mode;
        self.flow = Flow::default();
        self.apply_site_facts(sp);
        self.derived.clear();
        self.walk(body);
    }

    pub fn analyze_body(&mut self, sp: FnSpecId) {
        let Some(body) = self.ast.fnspecs[sp].body else {
            return;
        };
        self.setup_spec(sp);
        self.ge0
            .extend(self.gge0.iter().filter_map(|(&v, &ok)| ok.then_some(v)));

        let (mut b, mut s, mut vb) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut rb = std::mem::take(&mut self.rebound);
        self.with_kills_scope(
            Some(&mut b),
            Some(&mut s),
            Some(&mut vb),
            Some(&mut rb),
            |x| {
                x.flow = Flow::default();
                x.walk(body);
            },
        );
        self.rebound = rb;

        for v in self.wdecl.clone() {
            let d = &self.ast.vardefs[v];
            let ok = !d.captured && !d.is_global && !d.is_param;
            if ok
                && !self.wbad.contains(&v)
                && !self.addrof.contains(&v)
                && Self::int_base_var(self.ast, Some(v))
            {
                let c = self.cands.entry(v).or_default();
                if let Some(pids) = self.rel_pids.get(&v) {
                    for &p in pids {
                        if c.le.len() >= 8 {
                            break;
                        }
                        let rv = self.places.get(p as usize).and_then(|pl| pl.root_v);
                        if !s.contains(&p) && !rv.is_some_and(|r| vb.contains(&r)) {
                            c.le.push((p, 0));
                        }
                    }
                }
            }
        }

        if !self.cands.is_empty() {
            self.walk_body_mode(body, sp, Mode::Record);
            for (&v, c) in &self.cands {
                if !c.decl_seen {
                    continue;
                }
                self.ge0.extend(c.ge0.then_some(v));
                (!c.le.is_empty()).then(|| self.le_len.insert(v, c.le.clone()));
                let wk = self.wkinds.get(&v).copied().unwrap_or_default();
                let dec = !wk.inc && (!wk.setw || c.set_dec);
                let inc = !wk.dec && (!wk.setw || c.set_inc);
                (c.wrap_free && dec != inc).then(|| self.mono.insert(v, if inc { 1 } else { -1 }));
            }
        }

        self.walk_body_mode(body, sp, Mode::Judge);
    }

    fn note_site(&mut self, sp: FnSpecId, from: Option<FnSpecId>, uses: &mut UMap) {
        *self.nsites.entry(sp).or_default() += 1;
        *uses.entry(sp).or_default() += 1;
        if let Some(f) = from {
            self.callees.entry(f).or_default().push(sp);
        }
    }

    pub fn call_sites_in(&mut self, n: NodeId, from: Option<FnSpecId>, uses: &mut UMap) {
        let ci = self.ast.nodes[n]
            .call_info
            .as_ref()
            .map(|c| (c.spec, c.builtin, c.fmt_specs.clone(), c.dispatch.clone()));
        if let Some((spec, builtin, fmt_specs, dispatch)) = ci {
            if let Some(sp) = spec {
                if builtin < 0 {
                    self.note_site(sp, from, uses);
                } else {
                    self.opaque_sites.insert(sp);
                }
            }
            for (_, fs) in fmt_specs {
                self.opaque_sites.insert(fs);
                *uses.entry(fs).or_default() += 1;
            }
            dispatch.iter().for_each(|&d| self.note_site(d, from, uses));
        }
        let mut chs = Vec::new();
        crate::clone::walk::run_children(self.ast, n, |ch| chs.push(ch));
        for ch in chs {
            self.call_sites_in(ch, from, uses);
        }
    }

    fn root_trees(&self) -> Vec<NodeId> {
        let mut roots = Vec::new();
        self.ast.for_each_root_tree(|n| roots.push(n));
        roots
    }

    pub fn build_call_graph(&mut self) {
        let mut uses = HashMap::new();
        for sp in 0..self.ast.fnspecs.len() {
            if let (true, Some(b)) = (self.ast.fnspecs[sp].live, self.ast.fnspecs[sp].body) {
                self.call_sites_in(b, Some(sp), &mut uses);
            }
        }
        self.root_trees()
            .into_iter()
            .for_each(|rt| self.call_sites_in(rt, None, &mut uses));

        for (i, sp) in self.ast.fnspecs.iter().enumerate() {
            let u = uses.get(&i).copied().unwrap_or(0);
            if sp.live && (u != sp.uses || self.ast.functions[sp.sf].is_export) {
                self.opaque_sites.insert(i);
            }
        }

        let (mut vis, mut ord) = (BTreeSet::new(), Vec::new());
        for (sp, fs) in self.ast.fnspecs.iter().enumerate() {
            fs.live.then(|| self.visit_callees(sp, &mut vis, &mut ord));
        }
        self.callees_first = ord;
    }

    fn visit_callees(&self, sp: FnSpecId, vis: &mut BTreeSet<FnSpecId>, ord: &mut Vec<FnSpecId>) {
        if vis.insert(sp) {
            for &c in self.callees.get(&sp).into_iter().flatten() {
                self.visit_callees(c, vis, ord);
            }
            ord.push(sp);
        }
    }

    pub fn summarize_spec(&mut self, sp: FnSpecId) -> Effects {
        self.setup_spec(sp);
        self.eff_sum = Some(Effects::default());
        self.flow = Flow::default();
        self.mode = Mode::Kills;
        self.ast.fnspecs[sp].body.map(|b| self.walk(b));
        self.mode = Mode::Judge;
        self.eff_sum.take().unwrap_or_default()
    }

    pub fn compute_effects(&mut self) {
        for (sp, fs) in self.ast.fnspecs.iter().enumerate() {
            if fs.live && fs.body.is_none() {
                let e = self.effects.entry(sp).or_default();
                for (j, &at) in fs.arg_types.iter().enumerate() {
                    if self.ast.types[at].ref_sub().is_some() {
                        e.params.insert(j as i32);
                        e.int_params.insert(j as i32);
                    }
                }
            }
        }

        let mut changed = true;
        while changed {
            changed = false;
            for sp in self.callees_first.clone() {
                if self.ast.fnspecs[sp].body.is_some() {
                    let mut e = self.summarize_spec(sp);
                    let cur = self.effects.entry(sp).or_default();
                    e.merge(cur);
                    changed |= *cur != e;
                    *cur = e;
                }
            }
        }
    }

    pub fn setup_root_trees(&mut self) {
        self.reset_body();
        self.index_places();
        self.root_trees().into_iter().for_each(|n| self.mark(n));
    }

    fn check_global_tree(&mut self, n: NodeId) -> bool {
        clear_fields!(self => cands ge0);
        self.seed_globals = true;
        self.mode = Mode::Record;
        self.flow = Flow::default();
        self.walk(n);
        self.mode = Mode::Judge;
        self.seed_globals = false;
        let mut dropped = false;
        for (&v, c) in &self.cands {
            if let Some(ok) = self.gge0.get_mut(&v) {
                dropped |= *ok && !c.ge0;
                *ok &= c.ge0;
            }
        }
        dropped
    }

    fn touches_global(&self, sp: FnSpecId) -> bool {
        self.effects.get(&sp).is_some_and(|ef| {
            self.gge0
                .iter()
                .any(|(&v, &ok)| ok && ef.int_vars.contains(&v))
        })
    }

    pub fn validate_global_invariants(&mut self) {
        for &g in &self.ast.globals {
            if let (NodeKind::VarDecl { inits, .. }, [d]) =
                (&self.ast.nodes[g].kind, self.ast.nodes[g].defs.as_slice())
                && let [init] = inits.as_slice()
                && Self::int_base_var(self.ast, Some(*d))
            {
                let pos = matches!(
                    &self.ast.nodes[*init].kind,
                    NodeKind::IntLit { val, is_uns: false, .. } if *val >= 0
                );
                self.gge0.insert(*d, pos);
            }
        }
        if self.gge0.is_empty() {
            return;
        }
        for sp in 0..self.ast.fnspecs.len() {
            if self.ast.fnspecs[sp].live && self.ast.fnspecs[sp].body.is_some() {
                self.setup_spec(sp);
                self.gaddr.extend(&self.addrof);
            }
        }
        self.setup_root_trees();
        self.gaddr.extend(&self.addrof);
        for (&v, ok) in &mut self.gge0 {
            *ok &= !self.gaddr.contains(&v);
        }
        let mut dropped = true;
        while dropped && self.gge0.values().any(|&ok| ok) {
            dropped = false;
            self.setup_root_trees();
            for n in self.root_trees() {
                dropped |= self.check_global_tree(n);
            }
            for sp in 0..self.ast.fnspecs.len() {
                if self.ast.fnspecs[sp].live
                    && self.touches_global(sp)
                    && let Some(b) = self.ast.fnspecs[sp].body
                {
                    self.setup_spec(sp);
                    dropped |= self.check_global_tree(b);
                }
            }
        }
        clear_fields!(self => ge0 cands);
    }

    pub fn run_all(&mut self) {
        for t in &self.ast.types {
            if let (true, Some(ix)) = (t.is_index_t(), &t.ix) {
                self.index_arrays.extend(ix.arr);
            }
        }
        self.checkfree_spans();
        self.build_call_graph();
        self.compute_effects();
        self.validate_global_invariants();
        for &sp in self.callees_first.clone().iter().rev() {
            let fs = &self.ast.fnspecs[sp];
            (fs.live && fs.body.is_some()).then(|| self.analyze_body(sp));
        }
        self.setup_root_trees();
        self.mode = Mode::Judge;
        for n in self.root_trees() {
            self.flow = Flow::default();
            self.walk(n);
        }
    }

    pub fn verify_annotations(&self) -> usize {
        let mut fails = 0;
        for (fi, (fname, src)) in self.ast.sources.iter().enumerate() {
            for (idx, s) in src.lines().enumerate() {
                let (elide, keep) = (s.contains("bce:elide"), s.contains("bce:keep"));
                if elide || keep {
                    let &(el, kp) = self.line_out.get(&(fi, idx + 1)).unwrap_or(&(0, 0));
                    let bad = (elide && (el == 0 || kp > 0)) || (!elide && (kp == 0 || el > 0));
                    if bad {
                        let tag = if elide { "bce:elide" } else { "bce:keep" };
                        eprintln!(
                            "bce-test: {fname}:{}: annotated {tag}, but {el} elided / {kp} kept",
                            idx + 1
                        );
                        fails += 1;
                    }
                }
            }
        }
        fails
    }
}
