use super::state::*;
use crate::ast::*;
use crate::diag::Line;

impl Val {
    pub fn none(&self) -> bool {
        self.prov.roots.none()
    }

    pub fn set(
        &mut self,
        r: Option<VarDefId>,
        exact: bool,
        from: Option<VarDefId>,
        slotread: bool,
    ) {
        self.prov.roots.set(r, exact, from, slotread);
    }

    pub fn take_alts(&mut self, o: &Roots) {
        self.prov.roots.take_alts(o);
    }

    pub fn add_roots(&mut self, o: &Roots) -> bool {
        self.prov.roots.add_roots(o)
    }

    pub fn add_alt(&mut self, a: RootAlt) -> bool {
        self.prov.roots.add_alt(a)
    }

    pub fn weaken(&mut self) {
        self.prov.roots.weaken();
    }

    pub fn clear_reads(&mut self) {
        self.prov.roots.clear_reads();
    }

    pub fn exact(&self) -> bool {
        self.prov.roots.exact()
    }

    pub fn root(&self, vardefs: &[VarDef]) -> Option<VarDefId> {
        self.prov.roots.root(vardefs)
    }

    pub fn from(&self, vardefs: &[VarDef]) -> Option<VarDefId> {
        self.prov.roots.from(vardefs)
    }

    pub fn as_roots(&self) -> &Roots {
        &self.prov.roots
    }

    pub fn as_prov(&self) -> &Prov {
        &self.prov
    }
}

impl<'a> TypeCheck<'a> {
    pub fn record_val(&mut self, n: NodeId, v: &Val) {
        if !v.none() || v.holderset {
            self.nodevals.insert(n, v.clone());
        }
    }

    pub fn result_dest(&self, spec: FnSpecId, index: usize) -> Dest {
        Dest {
            result: Some(spec),
            resultindex: index,
            ..Default::default()
        }
    }

    pub fn uninit_ok(&mut self, t: TypeId) -> bool {
        self.class_of(t) == SizeClass::Fixed
    }

    pub fn cur_depth(&self) -> i32 {
        self.scopes.len() as i32
    }

    pub fn depth(&self, v: Option<VarDefId>) -> i32 {
        v.map_or(0, |id| self.ast.vardefs[id].depth)
    }

    pub fn roots_of(v: Option<VarDefId>) -> Roots {
        let mut r = Roots::default();
        r.set(v, true, None, false);
        r
    }

    pub fn temp_root(&mut self) -> VarDefId {
        let depth = self.cur_depth() + 1;
        let t = self
            .ast
            .new_var_def("<temporary>".to_string(), Line::default());
        self.ast.vardefs[t].is_temp = true;
        self.ast.vardefs[t].depth = depth;
        t
    }

    pub fn is_temp(&self, v: Option<VarDefId>) -> bool {
        v.is_some_and(|id| self.ast.vardefs[id].is_temp)
    }

    pub fn ref_root_of(&self, vd: VarDefId) -> Option<VarDefId> {
        if self.ast.vardefs[vd].ref_root_known {
            self.ast.vardefs[vd].ref_prov.roots.root(&self.ast.vardefs)
        } else {
            Some(self.temproot)
        }
    }

    pub fn ref_roots_of(&mut self, vd: VarDefId) -> Roots {
        if self.bound_anywhere(vd) && self.cur_real_frame().spec.is_some() {
            return self.global_var_read(vd).roots;
        }
        if self.ast.vardefs[vd].ref_root_known {
            return self.ast.vardefs[vd].ref_prov.roots.clone();
        }
        let mut r = Roots::default();
        if self.unbound_is_bottom() {
            r.set_unknown();
        } else {
            r.set(Some(self.temproot), false, None, false);
        }
        r
    }

    pub fn shrunk_type(&mut self, root: VarDefId, bound: Option<TypeId>) -> Option<TypeId> {
        if bound.is_some() {
            return bound;
        }
        if let Some(rt) = self.ast.vardefs[root].ty {
            return Some(self.load_type(rt));
        }
        if self.shrunkclass == Some(root) {
            self.shrunkclasstype
        } else {
            None
        }
    }

    pub fn needs_cycle_stack(&mut self, t: TypeId) -> bool {
        if self.class_of(t) == SizeClass::Root {
            self.any_field(t, |tc, ft| tc.class_of(ft) != SizeClass::Fixed)
        } else {
            self.class_of(t) != SizeClass::Fixed
        }
    }

    pub fn different_components(
        &mut self,
        a: Option<VarDefId>,
        within_a: bool,
        b: Option<VarDefId>,
        within_b: bool,
    ) -> bool {
        let (Some(va), Some(vb)) = (a, b) else {
            return false;
        };
        if !within_a || !within_b {
            return false;
        }
        let (Some(ba), Some(bb)) = (
            self.ast.vardefs[va].component_base,
            self.ast.vardefs[vb].component_base,
        ) else {
            return false;
        };
        self.ast.vardefs[va].component_field != self.ast.vardefs[vb].component_field
            && self.type_eq(ba, bb)
    }

    pub fn projected_from(&self, mut root: Option<VarDefId>, base: Option<VarDefId>) -> bool {
        let Some(b) = base else {
            return false;
        };
        while let Some(r) = root {
            if r == b {
                return true;
            }
            root = self.ast.vardefs[r].component_owner;
        }
        false
    }

    pub fn for_outer_vars<F: FnMut(&mut Self, VarDefId) -> bool>(
        &mut self,
        mut fi: usize,
        mut f: F,
    ) -> bool {
        loop {
            if let Some(decl_idx) = self.frames[fi].decl {
                let vars = self.declsites[decl_idx].vars.clone();
                for v in vars {
                    if f(self, v) {
                        return true;
                    }
                }
                return false;
            }
            let p = self.frames[fi].lexframe;
            if p < 0 {
                return false;
            }
            let pu = p as usize;
            let start = self.frames[pu].varbase;
            let end = self.frames[pu + 1].varbase;
            for i in (start..end).rev() {
                let v = self.vars[i];
                if f(self, v) {
                    return true;
                }
            }
            fi = pu;
        }
    }

    pub fn for_outer_fns<F: FnMut(&mut Self, OuterFn) -> bool>(
        &mut self,
        mut fi: usize,
        mut f: F,
    ) -> bool {
        loop {
            if let Some(decl_idx) = self.frames[fi].decl {
                let fns = self.declsites[decl_idx].fns.clone();
                for o in fns {
                    if f(self, o) {
                        return true;
                    }
                }
                return false;
            }
            let p = self.frames[fi].lexframe;
            if p < 0 {
                return false;
            }
            let pu = p as usize;
            let sb = self.frames[pu].scopebase;
            let se = self.frames[pu + 1].scopebase;
            let env = self.frames[pu].lexspec;
            for i in (0..self.localfns.len()).rev() {
                let (si, sf) = self.localfns[i];
                if si >= sb && si < se {
                    let serial = self.scopes[si].serial;
                    if f(
                        self,
                        OuterFn {
                            sf,
                            env,
                            scopeserial: serial,
                            order: i,
                        },
                    ) {
                        return true;
                    }
                }
            }
            fi = pu;
        }
    }

    pub fn in_scope(&self, v: VarDefId, idx: usize) -> bool {
        idx < self.vars.len() && self.vars[idx] == v
    }

    pub fn each_named_var<F: FnMut(&mut Self, usize)>(
        &mut self,
        fi: isize,
        spec: Option<FnSpecId>,
        mut f: F,
    ) {
        let named = self.named_frames(fi, spec);
        for k in named {
            let end = if k + 1 < self.frames.len() {
                self.frames[k + 1].varbase
            } else {
                self.vars.len()
            };
            let start = self.frames[k].varbase;
            for i in start..end {
                f(self, i);
            }
        }
    }

    pub fn kill_narrow(&mut self, vd: VarDefId) {
        self.ast.vardefs[vd].narrowed = None;
    }

    pub fn note_narrowed(&mut self, vd: VarDefId) {
        if !self.ast.vardefs[vd].is_global {
            return;
        }
        let gidx = self.ast.vardefs[vd].global_index;
        let pos = self
            .narrowedglobals
            .binary_search_by_key(&gidx, |&id| self.ast.vardefs[id].global_index);
        if let Err(idx) = pos {
            self.narrowedglobals.insert(idx, vd);
        }
    }

    pub fn set_narrowed(&mut self, vd: VarDefId, t: Option<TypeId>) {
        self.note_narrowed(vd);
        self.ast.vardefs[vd].narrowed = t;
    }

    pub fn in_discovery(&self) -> bool {
        self.cur.looppasses.iter().any(|lp| !lp.settled)
    }

    pub fn unbound_is_bottom(&mut self) -> bool {
        if !self.in_discovery() {
            return false;
        }
        if let Some(last) = self.cur.looppasses.last_mut() {
            last.sawunbound = true;
        }
        true
    }

    pub fn verdict_deferred(&mut self) -> bool {
        if !self.in_discovery() {
            return false;
        }
        for lp in &mut self.cur.looppasses {
            if !lp.settled {
                lp.deferred = true;
            }
        }
        true
    }

    pub fn note_fact(&mut self, vd: VarDefId, floor: usize) {
        let d = self.depth(Some(vd)) as usize;
        for lp in &mut self.cur.looppasses {
            if d <= lp.scopeidx && lp.scopeidx >= floor {
                lp.changed = true;
            }
        }
        for b in &mut self.outerbodies {
            for lp in &mut b.looppasses {
                if d <= lp.scopeidx && lp.scopeidx >= floor {
                    lp.changed = true;
                }
            }
        }
        for r in &mut self.cyclerounds {
            if d <= r.scopebase && r.scopebase >= floor {
                r.changed = true;
            }
        }
    }

    pub fn activation_floor(&self, mut root: Option<VarDefId>) -> usize {
        if !self.is_class_root(root) {
            return 0;
        }
        let mut r = root.unwrap();
        while let Some(owner) = self.ast.vardefs[r].component_owner {
            r = owner;
        }
        root = Some(r);
        for f in self.frames.iter().rev() {
            if f.isfunval {
                continue;
            }
            if let Some(spec) = f.spec
                && self.ast.fnspecs[spec].class_roots.contains(&r)
            {
                return f.scopebase;
            }
        }
        let _ = root;
        0
    }

    pub fn live_event_base(&self, holder: VarDefId) -> usize {
        let d = self.depth(Some(holder)) as usize;
        for lp in self.cur.looppasses.iter().rev() {
            if d > lp.scopeidx {
                return lp.eventbase;
            }
        }
        0
    }

    pub fn carried_event(&self, i: usize) -> bool {
        self.cur
            .looppasses
            .iter()
            .any(|lp| lp.firstbase <= i && i < lp.eventbase)
    }

    pub fn contents_of(&mut self, v: &Val) -> Roots {
        if v.holderset {
            return v.contents.clone();
        }
        if let Some(vt) = v.ty
            && !self.ast.types[vt].is_ref_or_slice()
            && !self.holds_plain_ref(vt)
        {
            return Roots::default();
        }
        if v.ty.is_none_or(|vt| self.ast.types[vt].is_ref_or_slice()) {
            v.prov.roots.clone()
        } else {
            Self::bounds(&v.prov.roots)
        }
    }

    pub fn bounds(at: &Roots) -> Roots {
        let mut r = at.clone();
        r.weaken();
        for a in &mut r.alts {
            a.from = None;
        }
        r
    }

    pub fn holder_source(&self, at: &Roots) -> Option<VarDefId> {
        if at.exact() && !self.is_temp(at.alts[0].root) {
            at.alts[0].root
        } else {
            None
        }
    }

    pub fn held_at(&self, at: &Roots, keepfrom: bool) -> Roots {
        if let Some(src) = self.holder_source(at) {
            if let Some(hh) = self.ast.vardefs[src].held_holder {
                return self.ast.vardefs[hh].contents.clone();
            }
            if let Some(st) = self.ast.vardefs[src].ty
                && !self.ast.vardefs[src].is_global
                && !self.ast.types[st].is_ref_or_slice()
            {
                return self.ast.vardefs[src].contents.clone();
            }
        }
        if !keepfrom {
            return Self::bounds(at);
        }
        let mut r = at.clone();
        r.weaken();
        r
    }
}
