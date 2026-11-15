use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn reset_local(&mut self, previous: VarDefId) -> VarDefId {
        let components = std::mem::take(&mut self.ast.vardefs[previous].components);
        for &c in &components {
            if c != usize::MAX {
                self.reset_local(c);
            }
        }
        let vd = &mut self.ast.vardefs[previous];
        let (captured, nonneguse, markuse, refwrite, slotref, constuse) = (
            vd.captured,
            vd.nonneg_use,
            vd.mark_use,
            vd.ref_write,
            vd.slot_ref,
            vd.const_use,
        );
        let constwhat = std::mem::take(&mut vd.const_what);
        let nonnegwhat = std::mem::take(&mut vd.nonneg_what);
        *vd = VarDef::new(String::new(), Line::default());
        vd.components = components;
        vd.captured = captured;
        vd.nonneg_use = nonneguse;
        vd.mark_use = markuse;
        vd.ref_write = refwrite;
        vd.slot_ref = slotref;
        vd.const_use = constuse;
        vd.const_what = constwhat;
        vd.nonneg_what = nonnegwhat;
        previous
    }

    pub fn root_component(&mut self, owner: VarDefId, t: TypeId, field: i32) -> VarDefId {
        let plain_t = self.ast.plain_of(t);
        let si_id = self.get_struct_inst(plain_t);
        let (ftypes_len, ftype, field_name) = {
            let si = &self.ast.structinsts[si_id];
            let st = si.st;
            assert!(self.ast.structs[st].is_root);
            (
                si.ftypes.len(),
                si.ftypes[field as usize].unwrap(),
                self.ast.structs[st].fields[field as usize].name.clone(),
            )
        };
        let is_class = self.is_class_root(Some(owner));
        let c = if is_class {
            let comps = self.ast.vardefs[owner].components.clone();
            if let Some(x) = comps.into_iter().find(|&x| {
                x != usize::MAX
                    && self.ast.vardefs[x].component_field == field
                    && self.ast.vardefs[x]
                        .component_base
                        .is_some_and(|cb| self.type_eq(cb, plain_t))
            }) {
                return x;
            }
            let c = self.ast.new_var_def(String::new(), Line::default());
            self.ast.vardefs[owner].components.push(c);
            c
        } else {
            if self.ast.vardefs[owner].components.len() < ftypes_len {
                self.ast.vardefs[owner]
                    .components
                    .resize(ftypes_len, usize::MAX);
            }
            let slot = self.ast.vardefs[owner].components[field as usize];
            if slot == usize::MAX {
                let named = self
                    .namedcomponents
                    .get(&(owner, field_name.clone()))
                    .copied();
                let c =
                    named.unwrap_or_else(|| self.ast.new_var_def(String::new(), Line::default()));
                self.ast.vardefs[owner].components[field as usize] = c;
                c
            } else {
                slot
            }
        };

        self.ast.vardefs[c].component_owner = Some(owner);
        self.ast.vardefs[c].component_field = field;
        self.ast.vardefs[c].component_base = Some(plain_t);

        if is_class {
            self.ast.vardefs[c].pool_class = self.ast.vardefs[owner].pool_class;
            self.ast.vardefs[c].grow_shrink = self.contains_grow_shrink(ftype);
            let mut gselems = Vec::new();
            self.grow_shrink_elems(ftype, &mut gselems);
            self.ast.vardefs[c].gs_elems = gselems;
            let mut classreach = Vec::new();
            self.reached_through_refs(ftype, &mut classreach);
            self.ast.vardefs[c].class_reach = classreach;
            let (mut elems, mut open) = (Vec::new(), Vec::new());
            self.array_elems_reached(ftype, &mut elems, &mut open);
            for e in elems {
                if self.elem_array_places(ftype, e) == 1 {
                    self.ast.vardefs[c].one_array.push(e);
                }
            }
        } else {
            self.ast.vardefs[c].ty = Some(ftype);
        }

        let owner_name = self.ast.vardefs[owner].name.clone();
        let (line, depth, owner_spec, is_global, is_var) = (
            self.ast.vardefs[owner].line,
            self.ast.vardefs[owner].depth,
            self.ast.vardefs[owner].owner_spec,
            self.ast.vardefs[owner].is_global,
            self.ast.vardefs[owner].is_var,
        );
        let vd_c = &mut self.ast.vardefs[c];
        vd_c.name = format!("{owner_name}.{field_name}");
        vd_c.line = line;
        vd_c.depth = depth;
        vd_c.owner_spec = owner_spec;
        vd_c.is_global = is_global;
        vd_c.is_var = is_var;
        vd_c.assigned = true;
        vd_c.maybe_assigned = true;

        if is_class && let Some(uses) = self.classuses.get(&owner).cloned() {
            for u in uses {
                let projected = ClassUse {
                    src: u.src,
                    byteview: u.byteview,
                    roots: self.project_roots(&u.roots, plain_t, field),
                };
                self.note_class_use(c, projected);
            }
        }
        c
    }

    pub fn project_roots(&mut self, parents: &Roots, t: TypeId, field: i32) -> Roots {
        let mut out = Roots {
            unknown: parents.unknown,
            alts: Vec::new(),
        };
        for a in &parents.alts {
            let can_project = if let Some(r) = a.root {
                self.is_class_root(Some(r))
                    || self.ast.vardefs[r].ty.is_some_and(|rt| {
                        let pr = self.ast.plain_of(rt);
                        let pt = self.ast.plain_of(t);
                        self.type_eq(pr, pt)
                    })
            } else {
                false
            };

            if can_project {
                let mut alt = *a;
                alt.root = Some(self.root_component(a.root.unwrap(), t, field));
                alt.projected = true;
                alt.slotread = false;
                alt.classread = false;
                out.add_alt(alt);
            } else {
                let d = self.depth(a.root);
                let is_global = a.root.is_none_or(|r| self.ast.vardefs[r].is_global);
                let candidates = self.root_candidates(t, d, is_global, true, false);
                let mut projected = Roots {
                    unknown: candidates.unknown,
                    alts: Vec::new(),
                };
                for b in candidates.alts {
                    let Some(br) = b.root else {
                        if !b.exact {
                            projected.add_alt(b);
                        }
                        continue;
                    };
                    if Some(br) == a.root {
                        continue;
                    }
                    if self.is_class_root(Some(br))
                        || self.ast.vardefs[br].ty.is_some_and(|rt| {
                            let pr = self.ast.plain_of(rt);
                            let pt = self.ast.plain_of(t);
                            self.type_eq(pr, pt)
                        })
                    {
                        let mut alt = b;
                        alt.root = Some(self.root_component(br, t, field));
                        alt.projected = true;
                        alt.slotread = false;
                        alt.classread = false;
                        projected.add_alt(alt);
                    }
                }
                if projected.none() {
                    projected.add_alt(RootAlt {
                        root: a.root,
                        exact: false,
                        from: a.from,
                        slotread: a.slotread,
                        classread: a.classread,
                        projected: false,
                    });
                }
                out.add_roots(&projected);
            }
        }
        out
    }

    pub fn class_param(&self, spec: FnSpecId, root: VarDefId, view: &mut bool) -> isize {
        let mut r = Some(root);
        while let Some(rid) = r {
            let n_params = self.ast.fnspecs[spec].params.len();
            for p in 0..n_params {
                *view = self.view_class_of(spec, p) == Some(rid);
                let p_vd = self.ast.fnspecs[spec].params[p];
                if self.ast.vardefs[p_vd]
                    .ref_prov
                    .roots
                    .root(&self.ast.vardefs)
                    == Some(rid)
                    || *view
                {
                    return p as isize;
                }
            }
            r = self.ast.vardefs[rid].component_owner;
        }
        -1
    }

    pub fn project_class(&mut self, root: VarDefId, base: VarDefId, args: &Roots) -> Roots {
        if root == base {
            return args.clone();
        }
        let owner = self.ast.vardefs[root]
            .component_owner
            .expect("root component owner missing");
        let base_roots = self.project_class(owner, base, args);
        let comp_base = self.ast.vardefs[root]
            .component_base
            .expect("component base missing");
        let comp_field = self.ast.vardefs[root].component_field;
        self.project_roots(&base_roots, comp_base, comp_field)
    }

    pub fn map_class(&mut self, spec: FnSpecId, root: VarDefId, args: &[Val]) -> Roots {
        let mut view = false;
        let p = self.class_param(spec, root, &mut view);
        if p < 0 || (p as usize) >= args.len() {
            let mut r = Roots::default();
            r.set(Some(root), true, None, false);
            return r;
        }
        let pu = p as usize;
        let base = if view {
            self.view_class_of(spec, pu)
        } else {
            let p_vd = self.ast.fnspecs[spec].params[pu];
            self.ast.vardefs[p_vd]
                .ref_prov
                .roots
                .root(&self.ast.vardefs)
        };
        let Some(base_vd) = base else {
            let mut r = Roots::default();
            r.set(Some(root), true, None, false);
            return r;
        };
        let arg_roots = if view {
            args[pu].held.roots.clone()
        } else {
            let pt = self.ast.fnspecs[spec].arg_types[pu];
            if is_ref_or_slice(&self.ast.types[pt]) {
                args[pu].prov.roots.clone()
            } else {
                self.contents_of(&args[pu])
            }
        };
        self.project_class(root, base_vd, &arg_roots)
    }
}
