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

        if let Some((vname, v, via)) = err {
            let where_str = self.where_line(self.ast.vardefs[v].line);
            let reason = if via {
                "the slice it refers to may point into "
            } else {
                "it may refer into "
            };
            self.error(
                at,
                format!(
                    "cannot {op} while {vname} (bound at {where_str}) is still used: {reason}{what} (§5.2)"
                ),
            );
        }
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
