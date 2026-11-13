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
        let unreached: Vec<FnId> = (0..self.ast.functions.len())
            .filter(|&sf| self.ast.functions[sf].specs.is_empty())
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
        self.check_standalone(spec);
        self.foreign_returns = false;
    }

    pub fn check_standalone(&mut self, spec: FnSpecId) {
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
                ra.pool = Some(pool);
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
                self.ast.vardefs[g].is_global = true;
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
