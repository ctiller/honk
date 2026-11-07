use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::walk::{children, node_named_arrays, run_children};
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
        if foreign {
            return;
        }
        let spec = self.ast.new_fn_spec(sf);
        let params = self.ast.functions[sf].params.clone();
        for p in params {
            let st = self.subst(p.ty.unwrap());
            self.ast.fnspecs[spec].arg_types.push(st);
        }
        self.check_standalone(spec);
    }

    pub fn check_exemplars(&mut self) {
        let mut todo = Vec::new();
        for sf in 0..self.ast.functions.len() {
            let f = &self.ast.functions[sf];
            if !f.specs.is_empty() || f.is_thread || f.is_nested || f.is_extern || f.body.is_none()
            {
                continue;
            }
            if f.is_generic() {
                todo.push(sf);
            }
        }
        if todo.is_empty() {
            return;
        }
        let base = self.ast.fnspecs.len();
        self.exemplarbase = base as isize;
        let saved_quiet = std::mem::replace(&mut self.quiet, true);
        for sf in todo {
            let from = self.ast.fnspecs.len();
            self.check_root(|tc| tc.check_exemplar(sf), false);
            for i in from..self.ast.fnspecs.len() {
                self.ast.fnspecs[i].exemplar = Some(sf);
            }
        }
        self.quiet = saved_quiet;
        for f in &mut self.ast.functions {
            f.specs
                .retain(|&sp| self.ast.fnspecs[sp].exemplar.is_none());
        }
        self.ast.exemplarspecs = self.ast.fnspecs.specs.split_off(base);
    }

    pub fn opaque_type(&mut self, name: String) -> TypeId {
        self.ast.new_type(
            TypeKind::Generic {
                name,
                ns: String::new(),
                args: Vec::new(),
                varmode: false,
                expansion_binding: 0,
                expansion_error: String::new(),
                opaque: true,
            },
            Line::default(),
        )
    }

    pub fn opaque_member(&mut self) -> TypeId {
        if let Some(om) = self.opaquemember {
            return om;
        }
        let om = self.opaque_type("?".to_string());
        self.opaquemember = Some(om);
        om
    }

    pub fn check_exemplar(&mut self, sf: FnId) {
        let spec = self.ast.new_fn_spec(sf);
        let generics = self.ast.functions[sf].generics.clone();
        let mut bindings = Vec::with_capacity(generics.len());
        for g in generics {
            let ot = self.opaque_type(g.name.clone());
            bindings.push((g.name, ot));
        }
        self.ast.fnspecs[spec].bindings = bindings.clone();
        let params = self.ast.functions[sf].params.clone();
        self.with_bindings(bindings, |tc| {
            for p in params {
                let at = if let Some(pty) = p.ty {
                    tc.subst(pty)
                } else {
                    tc.opaque_type(format!("type of {}", p.name))
                };
                tc.ast.fnspecs[spec].arg_types.push(at);
            }
        });
        self.check_standalone(spec);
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

    pub fn static_views_only(&mut self, g: VarDefId) -> bool {
        if self.ast.vardefs[g].is_var {
            return false;
        }
        let Some(gt) = self.ast.vardefs[g].ty else {
            return false;
        };
        // A self-relative reference "Points strictly within the same
        // enclosing array or storage root" (§3.9): the constant's own data.
        let pool_rel = |tc: &mut Self, t: TypeId| {
            tc.ast.types[t].is_rel_ref() && !tc.ast.types[t].is_self_rel_ref()
        };
        if self.reaches(gt, &pool_rel) {
            return false;
        }
        // Static data, or another constant global, which no one writes and
        // every worker shares (§11.1, §11.2).
        let constant = |tc: &Self, r: Option<VarDefId>| {
            r.is_none_or(|r| tc.ast.vardefs[r].is_global && !tc.ast.vardefs[r].is_var)
        };
        let statics = |r: &Roots| {
            !r.unknown && r.all(|a| constant(self, a.root) && (a.exact || a.root.is_some()))
        };
        if self.ast.types[gt].is_ref_or_slice() {
            statics(&self.ast.vardefs[g].ref_prov.roots)
        } else {
            statics(&self.ast.vardefs[g].contents)
        }
    }

    pub fn check_thread_globals(&mut self, entry: FnSpecId) {
        let mut seen = HashSet::new();
        let mut namedtypes = HashSet::new();
        let entry_sf = self.ast.fnspecs[entry].sf;
        let entry_name = self.ast.functions[entry_sf].name.clone();

        fn rec(
            tc: &mut TypeCheck<'_>,
            sp: FnSpecId,
            entry_name: &str,
            seen: &mut HashSet<FnSpecId>,
            namedtypes: &mut HashSet<TypeId>,
        ) {
            let Some(body) = tc.ast.fnspecs[sp].body else {
                return;
            };
            if !seen.insert(sp) {
                return;
            }
            fn walk(
                tc: &mut TypeCheck<'_>,
                n: NodeId,
                entry_name: &str,
                seen: &mut HashSet<FnSpecId>,
                namedtypes: &mut HashSet<TypeId>,
            ) {
                let mut arrays = Vec::new();
                node_named_arrays(tc.ast, n, namedtypes, &mut |a, _| arrays.push(a));
                for a in arrays {
                    if let Some(owner) = tc.ast.vardefs[a].component_owner {
                        let oname = tc.ast.vardefs[owner].name.clone();
                        tc.error(
                            n,
                            format!(
                                "thread programs cannot copy root global {oname} (named by a type reached from worker {entry_name}); construct worker-local state instead"
                            ),
                        );
                    }
                }
                if let NodeKind::Ident { name, .. } = &tc.ast.nodes[n].kind
                    && let Some(g) = tc.ast.nodes[n].vdef
                    && tc.ast.vardefs[g].is_global
                    && let Some(gt) = tc.ast.vardefs[g].ty
                {
                    let id_name = name.clone();
                    if tc.class_of(gt) == SizeClass::Root {
                        tc.error(
                            n,
                            format!(
                                "thread programs cannot copy root global {id_name} (reached from worker {entry_name}); construct worker-local state instead"
                            ),
                        );
                    }
                    if !tc.is_flat(gt) && !tc.static_views_only(g) {
                        let var_str = if tc.ast.vardefs[g].is_var {
                            " and is a var"
                        } else {
                            ""
                        };
                        tc.error(
                            n,
                            format!(
                                "thread programs may access only flat globals, and `let` globals whose references lead only to static data (§11.2): {id_name} holds references{var_str} (reached from worker {entry_name})"
                            ),
                        );
                    }
                }
                if let Some(ci) = tc.ast.nodes[n].call_info.clone() {
                    if let Some(cspec) = ci.spec {
                        let csf = tc.ast.fnspecs[cspec].sf;
                        if tc.ast.functions[csf].is_extern {
                            let fileidx = tc.ast.functions[csf].line.file_idx;
                            let pkgidx = tc.ast.file_pkg[fileidx];
                            if tc.ast.packages[pkgidx].main_thread_only {
                                let path = &tc.ast.sources[fileidx].0;
                                let stem = std::path::Path::new(path)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(path);
                                let qname = tc.ast.functions[csf].qname.clone();
                                tc.error(
                                    n,
                                    format!(
                                        "{stem} runs on the main thread only: {qname} is reached from worker {entry_name}"
                                    ),
                                );
                            }
                        }
                        rec(tc, cspec, entry_name, seen, namedtypes);
                    }
                    for d in ci.dispatch {
                        rec(tc, d, entry_name, seen, namedtypes);
                    }
                    for (_, fs) in ci.fmt_specs {
                        rec(tc, fs, entry_name, seen, namedtypes);
                    }
                }
                let mut kids = Vec::new();
                run_children(tc.ast, n, |c| kids.push(c));
                for c in kids {
                    walk(tc, c, entry_name, seen, namedtypes);
                }
            }
            walk(tc, body, entry_name, seen, namedtypes);
        }
        rec(self, entry, &entry_name, &mut seen, &mut namedtypes);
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
