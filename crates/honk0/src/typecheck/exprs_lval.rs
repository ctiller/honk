use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_lvalue(&mut self, n: NodeId) -> LVal {
        // An `excl` lend named as a place, as a branch is at a reference
        // destination, lends it all the same (§9.6); a call judges its own.
        if let Some(at) = self.ast.nodes[n].excl_at {
            let an_arg = self.cur.nodepath.iter().any(|e| {
                matches!(&self.ast.nodes[e.node].kind, NodeKind::Call { args, .. }
                    if args.iter().any(|&a| a == n || self.lent(a) == n))
            });
            if !an_arg {
                self.excl_lend_conflicts(n, at);
            }
        }
        let saved_dst = std::mem::take(&mut self.curdst);
        let pushed = self.descend(n);
        let lv = match self.ast.nodes[n].kind.clone() {
            NodeKind::Ident { name, ns } => {
                if !self.ast.nodes[n].expansion_error.is_empty() {
                    let err = self.ast.nodes[n].expansion_error.clone();
                    self.error(n, err);
                }
                let vd = match self.lookup_var(&name, &ns, Some(n)) {
                    Some(v) => v,
                    None => {
                        if let Some(kind) = self.scope_name_kind(&name) {
                            self.error(n, format!("{name} names a {kind}, not a variable"));
                        }
                        self.error(n, format!("unknown variable: {name}"));
                    }
                };
                if self.ast.vardefs[vd].is_global {
                    self.require_assigned(vd, n);
                }
                self.ast.nodes[n].vdef = Some(vd);
                if !self.flex_locals.is_empty() && self.flex_assign_lhs != Some(n) {
                    self.note_flex_use(vd, None);
                }
                let vd_ty = self.ast.vardefs[vd].ty;
                let narrowed = self.ast.vardefs[vd].narrowed;
                let is_cq = vd_ty.is_some_and(|t| self.ast.types[t].cq);
                let constant = self.ast.vardefs[vd].is_global && !self.ast.vardefs[vd].is_var;
                let mut prov = Prov::default();
                prov.roots.set(Some(vd), true, None, false);
                prov.byte_view = self.ast.vardefs[vd].content_byte_view;
                prov.writable = !self.ast.vardefs[vd].copy_bind && !is_cq && !constant;
                prov.const_path = is_cq || constant;
                prov.reusable = self.ast.vardefs[vd].reusable;
                let lv = LVal {
                    ty: if narrowed.is_some() { narrowed } else { vd_ty },
                    var: Some(vd),
                    prov,
                    letbound: !self.ast.vardefs[vd].is_var,
                    letname: self.ast.vardefs[vd].name.clone(),
                    copyof: if self.ast.vardefs[vd].copy_bind {
                        Some(vd)
                    } else {
                        None
                    },
                    ..Default::default()
                };
                self.ast.nodes[n].expr_type = vd_ty;
                if let Some(lt) = lv.ty {
                    let v = Val {
                        ty: Some(self.load_type(lt)),
                        prov: if is_ref_or_slice(&self.ast.types[lt]) {
                            self.ref_prov_of(vd)
                        } else {
                            lv.prov.clone()
                        },
                        ..Default::default()
                    };
                    self.record_val(n, &v);
                }
                lv
            }
            NodeKind::Dot { obj, .. } => {
                let mut lv = self.lvalue_base(obj);
                let base = lv.ty;
                self.deref_lvalue(&mut lv, obj);
                self.check_accessor_owner(
                    n,
                    self.ast.nodes[n].accessor_owner,
                    lv.ty.unwrap(),
                    None,
                    None,
                );
                self.resolve_member_lvalue(&mut lv, n);
                if lv.intemp
                    && let (Some(b), Some(lt)) = (base, lv.ty)
                {
                    self.no_rel_ref_temp_read(obj, b, lt);
                }
                self.ast.nodes[n].expr_type = lv.ty;
                let cr = self.container_read(lv.clone());
                self.record_val(n, &cr);
                lv
            }
            NodeKind::Index { obj, idx } => {
                let mut lv = self.lvalue_base(obj);
                self.deref_lvalue(&mut lv, obj);
                self.slice_provenance(&mut lv, obj);
                let lv_ty = lv.ty.unwrap();
                let elem = match self.ast.types[lv_ty].kind {
                    TypeKind::Slice { sub } => sub,
                    TypeKind::Array { sub, .. } => {
                        let line = self.ast.nodes[n].line;
                        self.require_complete(lv_ty, line);
                        sub
                    }
                    _ => {
                        let tstr = self.type_str(lv_ty);
                        self.error(n, format!("cannot index a value of type {tstr}"));
                    }
                };
                if self.class_of(elem) != SizeClass::Fixed {
                    let k = if matches!(self.ast.types[lv_ty].kind, TypeKind::Slice { .. }) {
                        "slices"
                    } else {
                        "arrays"
                    };
                    self.error(n, format!("{k} of variable-size elements cannot be indexed, only iterated; for random access, keep your own array of references to them (§3.3)"));
                }
                if lv.intemp {
                    self.no_rel_ref_temp_read(obj, lv_ty, elem);
                }
                self.check_int_any(idx);
                if self.ast.types[lv_ty].cq {
                    lv.prov.writable = false;
                    lv.prov.const_path = true;
                }
                lv.letbound = false;
                lv.ty = Some(elem);
                lv.var = None;
                lv.fromstorage = true;
                lv.isslot = true;
                lv.isvarint = is_varint_t(&self.ast.types[elem]);
                self.ast.nodes[n].expr_type = lv.ty;
                let cr = self.container_read(lv.clone());
                self.record_val(n, &cr);
                lv
            }
            _ => self.error(n, "not an assignable location"),
        };
        if pushed {
            self.ascend(n);
        }
        self.curdst = saved_dst;
        lv
    }

    pub fn lvalue_base(&mut self, n: NodeId) -> LVal {
        let saved_dst = std::mem::take(&mut self.curdst);
        let res = if matches!(
            self.ast.nodes[n].kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
        ) {
            self.check_lvalue(n)
        } else {
            let v = self.check_v(n, None);
            self.no_untyped_empty_array(&v, n, "an index, slice or field of it");
            self.ast.nodes[n].expr_type = v.ty;
            let mut lv = LVal {
                ty: v.ty,
                prov: v.prov.clone(),
                ..Default::default()
            };
            lv.intemp = self.temp_contents(&v, &mut lv.contents);
            if lv.intemp {
                let root = v.root(&self.ast.vardefs);
                lv.prov.roots.set(root, true, None, false);
            }
            lv
        };
        self.curdst = saved_dst;
        res
    }

    pub fn deref_lvalue(&mut self, lv: &mut LVal, at: NodeId) {
        let ty = match lv.ty {
            Some(t) if matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) => t,
            _ => return,
        };
        if is_optional(&self.ast.types[ty]) {
            self.error(
                at,
                "optional value must be narrowed (if/guard/assert) before use",
            );
        }
        if let Some(vd) = lv.var {
            self.require_assigned(vd, at);
            lv.prov = self.ref_prov_of(vd);
        } else if lv.fromstorage {
            self.read_back_lval(lv);
        }
        let sub = match self.ast.types[ty].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => unreachable!(),
        };
        lv.ty = Some(sub);
        lv.prov.reached = Some(self.load_type(sub));
        if !lv.prov.writable || self.ast.types[ty].cq {
            lv.prov.const_path = true;
        }
        lv.var = None;
        lv.letbound = false;
        lv.throughref = true;
        lv.isslot = false;
        lv.prov.roots.clear_reads();
        if is_varint_t(&self.ast.types[sub]) {
            lv.isvarint = true;
        }
    }

    /// The type global `vd`'s declaration writes, if it writes one.
    fn declared_global_type(&self, vd: VarDefId) -> Option<TypeId> {
        let d = &self.ast.vardefs[vd];
        self.ast
            .globals
            .iter()
            .find_map(|&g| match &self.ast.nodes[g].kind {
                NodeKind::VarDecl { names, ty, .. }
                    if names.first() == Some(&d.name) && self.ast.nodes[g].line == d.line =>
                {
                    *ty
                }
                _ => None,
            })
    }

    /// Erased proof code's reads (`reads`, identifier nodes) here: each
    /// local of this function it names must be assigned (§4.4). The first
    /// that may not be is reported.
    pub fn check_ghost_reads(&mut self, reads: &[NodeId]) {
        let top = self.frames.len() - 1;
        let varbase = self.frames[top].varbase;
        for &r in reads {
            let NodeKind::Ident { name, .. } = &self.ast.nodes[r].kind else {
                continue;
            };
            let found = (varbase..self.vars.len())
                .rev()
                .map(|i| self.vars[i])
                .find(|&v| &self.ast.vardefs[v].name == name);
            if let Some(v) = found
                && !self.ast.vardefs[v].is_global
                && !self.ast.vardefs[v].assigned
            {
                self.require_assigned(v, r);
                return;
            }
        }
    }

    pub fn require_assigned(&mut self, vd: VarDefId, at: NodeId) {
        if self.ast.vardefs[vd].assigned {
            return;
        }
        if self.failedglobals.contains(&vd) {
            self.abandon();
        }
        // A global array's length is fixed by its type (§3.3): reading it is
        // no use of the value, unless that size is itself still being found.
        let len_of = self.ast.nodes.iter().any(
            |m| matches!(&m.kind, NodeKind::Dot { obj, name: f, .. } if *obj == at && f == "len"),
        );
        // A later global's type is the one it declares (§11.1: its `.len`
        // is "known without running code"). Its size is found once; a read
        // of it while that is under way is a cycle.
        if len_of
            && self.ast.vardefs[vd].is_global
            && self.ast.vardefs[vd].ty.is_none()
            && let Some(t) = self.declared_global_type(vd)
        {
            self.ast.vardefs[vd].ty = Some(t);
            if matches!(
                self.ast.types[t].kind,
                TypeKind::Array {
                    akind: ArrayKind::Fixed,
                    ..
                }
            ) {
                self.array_size(t);
            }
        }
        if len_of
            && self.ast.vardefs[vd].is_global
            && let Some(t) = self.ast.vardefs[vd].ty
            && let TypeKind::Array {
                size,
                akind: ArrayKind::Fixed,
                ..
            } = self.ast.types[t].kind
        {
            if size >= 0 {
                return;
            }
            let name = self.ast.vardefs[vd].name.clone();
            self.error(at, format!("cycle among sizes: {name}.len (§3.3)"));
        }
        let name = &self.ast.vardefs[vd].name;
        let order = if self.ast.vardefs[vd].is_global {
            let where_str = self.where_line(self.ast.vardefs[vd].line);
            format!(
                ": globals initialize in declaration order, imported files first (§11.1), so {name} has no value until its initializer at {where_str} has run"
            )
        } else {
            String::new()
        };
        self.error(
            at,
            format!("variable {name} may be used before it is assigned{order}"),
        );
    }

    pub fn slice_provenance(&mut self, lv: &mut LVal, at: NodeId) {
        let ty = match lv.ty {
            Some(t) if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) => t,
            _ => return,
        };
        let sub = match self.ast.types[ty].kind {
            TypeKind::Slice { sub } => sub,
            _ => unreachable!(),
        };
        if let Some(vd) = lv.var {
            self.require_assigned(vd, at);
            lv.prov = self.ref_prov_of(vd);
        } else {
            if lv.fromstorage {
                self.read_back_lval(lv);
            } else if lv.throughref {
                lv.prov = self.slot_view(&lv.prov, ty);
            }
        }
        lv.prov.reached = Some(sub);
        lv.var = None;
    }

    pub fn read_back_lval(&mut self, lv: &mut LVal) {
        let ty = match lv.ty {
            Some(t) if is_ref_or_slice(&self.ast.types[t]) => t,
            _ => return,
        };
        let pointee = match self.ast.types[ty].kind {
            TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } => sub,
            _ => unreachable!(),
        };
        let (is_u8_p, is_cq) = (is_u8(&self.ast.types[pointee]), self.ast.types[ty].cq);
        let mut byteview = lv.prov.byte_view;
        for a in &lv.prov.roots.alts {
            if let Some(root) = a.root {
                let v = &self.ast.vardefs[root];
                let held_bv = v
                    .held_holder
                    .is_some_and(|hh| self.ast.vardefs[hh].content_byte_view);
                if v.content_byte_view || held_bv || (v.is_global && is_cq && is_u8_p) {
                    byteview = true;
                    break;
                }
            }
        }
        lv.prov.byte_view = byteview;
        let slotread = lv.isslot && self.slot_readable(ty);
        let contents_ptr = if lv.intemp { Some(&lv.contents) } else { None };
        let rb = self.read_back_root(
            ty,
            &lv.prov.roots,
            lv.prov.byte_view,
            contents_ptr,
            slotread,
            true,
        );
        lv.prov.roots.take_alts(&rb);
        for a in &mut lv.prov.roots.alts {
            a.slotread = slotread;
        }
        lv.prov.fresh_view = false;
        lv.prov.reached = None;
        lv.intemp = false;
        lv.prov.writable = if lv.isslot {
            self.slot_load_writable(ty, lv.prov.writable, lv.prov.const_path)
        } else {
            lv.prov.writable && !self.ast.types[ty].cq
        };
    }

    pub fn slot_load_writable(&mut self, t: TypeId, path: bool, const_path: bool) -> bool {
        let selfrel = is_self_rel_ref(&self.ast.types[t]);
        !self.ast.types[t].cq && !const_path && (path || !selfrel)
    }

    pub fn container_read(&mut self, mut lv: LVal) -> Val {
        let mut v = Val::default();
        let ty = lv.ty.expect("a checked lvalue has a type");
        if matches!(self.ast.types[ty].kind, TypeKind::Slice { .. }) {
            v.slot = lv.prov.clone();
            v.hasslot = true;
        }
        self.read_back_lval(&mut lv);
        let loaded = self.load_type(lv.ty.unwrap());
        v.ty = Some(loaded);
        v.prov = lv.prov.clone();
        if !is_ref_or_slice(&self.ast.types[loaded]) && self.holds_plain_ref(loaded) {
            if lv.intemp {
                v.contents = lv.contents.roots.clone();
            } else {
                v.contents = self.held_at(&lv.prov.roots, false);
                for a in &mut v.contents.alts {
                    a.slotread = lv.isslot;
                }
            }
            v.holderset = true;
            v.holderfrom = if lv.intemp {
                lv.contents.from
            } else {
                self.holder_source(&lv.prov.roots)
            };
            self.mark_class_copy(&mut v);
        }
        if !is_ref_or_slice(&self.ast.types[loaded]) && self.ast.types[lv.ty.unwrap()].cq {
            v.prov.writable = false;
        }
        v.lvalue = !matches!(self.ast.types[loaded].kind, TypeKind::Ref { .. });
        if is_varint_t(&self.ast.types[lv.ty.unwrap()]) {
            v.isvarint = true;
            v.prov.writable = false;
        }
        v
    }
}
