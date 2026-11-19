use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_stmt_expr(&mut self, n: NodeId) {
        if matches!(
            self.ast.nodes[n].kind,
            NodeKind::StructDecl(_) | NodeKind::EnumDecl(_) | NodeKind::AliasDecl(_)
        ) {
            return self.erase_type_decl(n);
        }
        let saved_dest = std::mem::take(&mut self.curdst);
        let saved_inreturn = std::mem::replace(&mut self.inreturn, false);
        let pushed = self.descend(n);
        match &self.ast.nodes[n].kind {
            NodeKind::IfExpr { .. } => {
                self.check_if(n, None, false);
                self.ast.nodes[n].expr_type = Some(self.ast.void_type);
            }
            NodeKind::Block { .. } => {
                self.check_block_val(n, None, false);
                self.ast.nodes[n].expr_type = Some(self.ast.void_type);
            }
            NodeKind::MatchExpr { .. } => {
                self.check_match(n, None, false);
                self.ast.nodes[n].expr_type = Some(self.ast.void_type);
            }
            NodeKind::EarlyBlock(_) => {
                self.check_early_block(n, None, false);
                self.ast.nodes[n].expr_type = Some(self.ast.void_type);
            }
            NodeKind::LoopExpr { .. } => {
                self.check_loop(n, None, false);
                self.ast.nodes[n].expr_type = Some(self.ast.void_type);
            }
            _ => {
                let mut n_mut = n;
                let v = self.check_value(&mut n_mut, None, true, false, false);
                self.no_untyped_empty_array(&v, n, "a statement");
            }
        }
        if pushed {
            self.ascend(n);
        }
        self.curdst = saved_dest;
        self.inreturn = saved_inreturn;
    }

    pub fn check_var_decl(&mut self, vd: NodeId, global: bool) {
        let (is_var, is_const, by_ref, results, names, ty, mut inits) =
            match &self.ast.nodes[vd].kind {
                NodeKind::VarDecl {
                    is_var,
                    is_const,
                    by_ref,
                    results,
                    names,
                    ty,
                    inits,
                    ..
                } => (
                    *is_var,
                    *is_const,
                    *by_ref,
                    *results,
                    names.clone(),
                    *ty,
                    inits.clone(),
                ),
                _ => unreachable!(),
            };
        let line = self.ast.nodes[vd].line;
        let reusable = self.ast.nodes[vd].reusable;

        let ann = if let Some(type_id) = ty {
            self.const_names_in(type_id);
            self.value_names_in_type(type_id);
            let subst_t = self.subst(type_id);
            let mut dt = self.decl_type(type_id, subst_t);
            // A primitive type is shared, so only the declaration knows where it was written.
            let type_line = match self.ast.types[dt].kind {
                TypeKind::PrimInt(_) => self.ast.surface.decl_type_at.get(&line).copied(),
                // A specialization's type: where it is written.
                _ if dt != type_id => Some(self.ast.types[type_id].line)
                    .filter(|w| w.line == line.line && w.file_idx == line.file_idx),
                _ => None,
            };
            self.validate_type(
                dt,
                type_line.unwrap_or(line),
                if global {
                    ValidPos::Global as i32
                } else {
                    ValidPos::Local as i32
                },
            );
            if is_const {
                dt = self.ast.const_of(dt);
            }
            Some(dt)
        } else {
            None
        };

        let fi = self.frames.len() - 1;
        let mut calls = self.frames[fi].cyclecalls;

        let make_def = |tc: &mut Self, i: usize| -> VarDefId {
            if global {
                return tc.ast.nodes[vd].defs[i];
            }
            let cur_len = tc.ast.nodes[vd].defs.len();
            let d = if i < cur_len {
                let prev = tc.ast.nodes[vd].defs[i];
                tc.reset_local(prev)
            } else {
                let new_id = tc.ast.new_var_def(names[i].clone(), line);
                tc.ast.nodes[vd].defs.push(new_id);
                new_id
            };
            tc.ast.vardefs[d].decl = Some(vd);
            tc.ast.vardefs[d].name = names[i].clone();
            tc.ast.vardefs[d].line = line;
            tc.ast.vardefs[d].is_var = is_var;
            tc.ast.vardefs[d].reusable = reusable;
            tc.ast.vardefs[d].result_temp = results;
            tc.ast.vardefs[d].depth = tc.cur_depth();
            tc.ast.vardefs[d].owner_spec = tc.frames.last().and_then(|f| f.spec);
            d
        };

        let finish = |tc: &mut Self,
                      d: VarDefId,
                      mut t: TypeId,
                      v: Option<&Val>,
                      init: Option<NodeId>,
                      calls: i32| {
            if is_const
                || (ann.is_none()
                    && v.is_some_and(|val| tc.is_ref_or_slice(t) && !val.prov.writable))
            {
                t = tc.ast.const_of(t);
            }
            // (an initializer none of whose paths completes leaves the
            // binding unreached, §7.3)
            if matches!(tc.ast.types[t].kind, TypeKind::Void)
                && !tc.pending_locals.contains(&t)
                && (tc.reachable || v.is_none())
            {
                tc.error(vd, "initializer has no value");
            }
            if matches!(tc.ast.types[t].kind, TypeKind::Fn { .. }) {
                tc.error(
                    vd,
                    "function values are compile-time only and cannot be stored (§7.6)",
                );
            }
            tc.ast.vardefs[d].ty = Some(t);
            if global {
                tc.check_var_extent(d, vd);
            }
            if let Some(val) = v {
                if tc.is_ref_or_slice(t) {
                    tc.bind_ref_provenance(d, val);
                    if tc.ast.types[t].cq {
                        tc.ast.vardefs[d].ref_prov.writable = false;
                    }
                    if global && ann.is_none() && !val.isnull {
                        let pointee = tc.pointee_of(t);
                        let init_line = init.map_or(line, |in_id| tc.ast.nodes[in_id].line);
                        tc.note_global_binding(
                            d,
                            val.as_roots(),
                            val.prov.byte_view,
                            Some(pointee),
                            init_line,
                        );
                    }
                } else if tc.holds_plain_ref(t) {
                    tc.note_holder_binding(d, val, init.unwrap());
                }
            }
            if !global {
                tc.check_cycle_init(d, fi, calls);
                tc.vars.push(d);
                let comps = tc.ast.vardefs[d].components.clone();
                for c in comps {
                    tc.vars.push(c);
                }
            }
        };

        if inits.is_empty() && ann.is_none() && !global {
            // `var x;`: the first value assigned gives its type (§4.4).
            for i in 0..names.len() {
                let d = make_def(self, i);
                let t = self.ast.new_type(TypeKind::Void, line);
                self.pending_locals.insert(t);
                self.ast.vardefs[d].assigned = false;
                self.ast.vardefs[d].maybe_assigned = false;
                finish(self, d, t, None, None, calls);
            }
            return;
        }
        if inits.is_empty() {
            if ann.is_none() {
                self.error(vd, "a declaration without an initializer needs a type");
            }
            let ann_ty = ann.unwrap();
            if !self.uninit_ok(ann_ty) {
                let ts = self.type_str(ann_ty);
                self.error(
                    vd,
                    format!("a value of type {ts} must be constructed at its declaration (§4.2)"),
                );
            }
            for i in 0..names.len() {
                let d = make_def(self, i);
                self.ast.vardefs[d].assigned = false;
                self.ast.vardefs[d].maybe_assigned = false;
                finish(self, d, ann_ty, None, None, calls);
            }
            return;
        }

        if inits.len() == 1 && names.len() > 1 {
            if ann.is_some() {
                self.error(
                    vd,
                    "a type annotation is not supported on multi-value bindings",
                );
            }
            let mut defs = Vec::new();
            let mut dests = Vec::new();
            for i in 0..names.len() {
                let d = make_def(self, i);
                defs.push(d);
                dests.push(Dest::from_var(d, false));
            }
            let saved_mdn = self.multidestnode;
            let saved_md = std::mem::replace(&mut self.multidests, dests);
            self.multidestnode = Some(inits[0]);
            let mut init_node_0 = inits[0];
            self.check_value(&mut init_node_0, None, true, false, false);
            inits[0] = init_node_0;
            if let NodeKind::VarDecl {
                inits: vd_inits, ..
            } = &mut self.ast.nodes[vd].kind
            {
                vd_inits[0] = init_node_0;
            }
            self.multidestnode = saved_mdn;
            self.multidests = saved_md;

            let call_ret_count = match &self.ast.nodes[inits[0]].kind {
                NodeKind::Call { .. } => self.ast.nodes[inits[0]]
                    .call_info
                    .as_ref()
                    .map(|ci| ci.ret_types.len()),
                _ => None,
            };
            if call_ret_count != Some(names.len()) {
                let target_word = if results { "targets" } else { "names" };
                let call_str = match call_ret_count {
                    Some(cnt) => format!(", and the call gives {cnt}"),
                    None => String::new(),
                };
                self.error(
                    vd,
                    format!(
                        "{} {target_word} need that many values{call_str}",
                        names.len()
                    ),
                );
            }
            let rets = self.lastcallrets.clone();
            for i in 0..names.len() {
                let d = defs[i];
                self.ast.vardefs[d].assigned = true;
                self.ast.vardefs[d].maybe_assigned = true;
                let rv = if by_ref || self.is_non_fixed_ref(&rets[i]) {
                    rets[i].clone()
                } else {
                    self.decay_ref(&rets[i])
                };
                if rets[i].ty.is_some_and(|rt| self.is_plain_ref(rt))
                    && !rv.ty.is_some_and(|rt| self.is_ref_or_slice(rt))
                {
                    self.no_rel_ref_copy(inits[0], rv.ty.unwrap(), i, Some(vd), Some(&rv));
                }
                self.check_binding_root(d, &rv, inits[0]);
                finish(self, d, rv.ty.unwrap(), Some(&rv), Some(inits[0]), calls);
            }
            return;
        }

        if inits.len() != names.len() {
            self.error(
                vd,
                format!(
                    "{} name(s) with {} initializer(s)",
                    names.len(),
                    inits.len()
                ),
            );
        }
        for i in 0..names.len() {
            let d = make_def(self, i);
            let mut v;
            calls = self.frames[fi].cyclecalls;
            let init_node = inits[i];
            {
                let is_ref_or_slice_ann = ann.is_some_and(|a| self.is_ref_or_slice(a));
                let saved_curdst =
                    std::mem::replace(&mut self.curdst, Dest::from_var(d, is_ref_or_slice_ann));
                let saved_rootinit = self.rootinit;
                let saved_rootowner = self.rootowner;
                self.rootinit = Some(init_node);
                self.rootowner = Some(d);
                let saved_constslot = self.constslot;
                self.constslot = ann.is_some();

                let refinit_synth = match &self.ast.nodes[init_node].kind {
                    NodeKind::Unary { expr, .. } if self.ast.nodes[init_node].synth => Some(*expr),
                    _ => None,
                };
                let mut curr_init = if let Some(child) = refinit_synth {
                    child
                } else {
                    init_node
                };

                let is_bitand_unary = match &self.ast.nodes[curr_init].kind {
                    NodeKind::Unary { op, .. } => *op == TType::BitAnd,
                    _ => false,
                };

                if by_ref && ann.is_none() {
                    v = self.check_v(curr_init, None);
                    if v.isnull {
                        self.error(curr_init, "null needs an annotated optional type");
                    }
                    if v.lvalue && !v.ty.is_some_and(|vt| self.is_ref_or_slice(vt)) {
                        curr_init = self.auto_ref(curr_init, &mut v, true);
                    } else if !v.ty.is_some_and(|vt| self.is_ref_or_slice(vt)) {
                        self.error(curr_init, ".= binds a reference: the initializer must be a reference, a slice, or storage (a variable, field or element)");
                    }
                    self.ast.nodes[curr_init].expr_type = v.ty;
                } else if ann.is_none() && is_bitand_unary {
                    v = self.check_v(curr_init, None);
                    self.ast.nodes[curr_init].expr_type = v.ty;
                    if self.is_non_fixed_ref(&v) {
                        let child_node = match &self.ast.nodes[curr_init].kind {
                            NodeKind::Unary { expr, .. } => *expr,
                            _ => unreachable!(),
                        };
                        let es = self.expr_str(child_node);
                        self.warn(
                            curr_init,
                            format!("redundant &: {es} binds by reference without it (§4.1)"),
                        );
                    }
                } else {
                    v = self.check_value(&mut curr_init, ann, false, false, ann.is_none());
                    if ann.is_none() && self.is_non_fixed_lvalue(&v) {
                        curr_init = self.auto_ref(curr_init, &mut v, true);
                    }
                }

                if let NodeKind::VarDecl {
                    inits: vd_inits, ..
                } = &mut self.ast.nodes[vd].kind
                {
                    vd_inits[i] = curr_init;
                }

                self.curdst = saved_curdst;
                self.rootinit = saved_rootinit;
                self.rootowner = saved_rootowner;
                self.constslot = saved_constslot;
            }

            let curr_init = match &self.ast.nodes[vd].kind {
                NodeKind::VarDecl {
                    inits: vd_inits, ..
                } => vd_inits[i],
                _ => unreachable!(),
            };

            if self.is_untyped_empty_array(v.ty) && ann.is_none() {
                if !matches!(self.ast.nodes[curr_init].kind, NodeKind::ArrayLit { .. }) {
                    self.error(curr_init, format!("cannot infer the element type of []: only a var whose whole initializer is [] takes it from what goes into it first (§4.2); annotate the type of {}", names[i]));
                }
                if !is_var {
                    self.error(curr_init, "a let bound to [] can never receive elements; annotate its type, or make it a var");
                }
                let pty = self.pending_array(self.ast.nodes[curr_init].line);
                v.ty = Some(pty);
                self.ast.nodes[curr_init].expr_type = Some(pty);
                v.emptyarr = false;
            }

            if v.isnull && ann.is_none() {
                self.error(curr_init, "null needs an annotated optional type");
            }
            if ann.is_none() {
                self.no_rel_ref_copy(curr_init, v.ty.unwrap(), 0, Some(vd), Some(&v));
                self.check_binding_root(d, &v, curr_init);
            }
            self.ast.vardefs[d].assigned = true;
            self.ast.vardefs[d].maybe_assigned = true;
            self.ast.vardefs[d].nonneg = !is_var && v.nonneg;
            self.ast.vardefs[d].nonneg_from = if self.ast.vardefs[d].nonneg {
                v.nonnegfrom
            } else {
                None
            };

            let vt = v.ty.map(|t| self.load_type(t));
            let fltlit = vt.is_some_and(|t| {
                matches!(
                    self.ast.types[t].kind,
                    TypeKind::PrimFloat { is_f32: false }
                ) && self.lit_float(&v)
            });
            let integer = if !is_var && !by_ref {
                self.integer_initializer_value(curr_init, &v, ann)
            } else {
                None
            };
            let cached = integer.as_ref().unwrap_or(&v);
            let constlit = !is_var && ann.is_none() && !by_ref && (integer.is_some() || fltlit);
            let constint = integer.is_some();
            self.ast.vardefs[d].const_int = constint;
            self.ast.vardefs[d].const_lit = constlit;
            self.ast.vardefs[d].const_not = constlit && cached.notconst;
            self.ast.vardefs[d].const_val = if cached.notconst {
                !cached.litlo
            } else {
                cached.ival
            };
            self.ast.vardefs[d].const_uns = cached.uns;
            self.ast.vardefs[d].const_flt = v.ck == ConstKind::Flt;
            self.ast.vardefs[d].const_fval = v.fval;
            self.ast.vardefs[d].const_from = if constlit || constint {
                cached.constfrom
            } else {
                None
            };

            finish(
                self,
                d,
                ann.unwrap_or_else(|| v.ty.unwrap()),
                Some(&v),
                Some(curr_init),
                calls,
            );

            if !is_var
                && !global
                && let NodeKind::Dot { obj, name, .. } = &self.ast.nodes[curr_init].kind
                && name == "len"
                && let Some(dty) = self.ast.vardefs[d].ty
                && matches!(self.ast.types[dty].kind, TypeKind::PrimInt(IntStorage::I64))
            {
                self.ast.vardefs[d].mark_of = Some(*obj);
            }
        }
        // A reference declared `append` bound to a local holding less (§9.6).
        if let (Some(t), [init]) = (ty, inits.as_slice())
            && !global
        {
            self.check_rebind_right(t, *init);
        }
    }

    pub fn check_binding_root(&mut self, d: VarDefId, v: &Val, at: NodeId) {
        let Some(t) = v.ty else {
            return;
        };
        if v.isnull {
            return;
        }
        let isrs = self.is_ref_or_slice(t);
        if !isrs && !self.holds_plain_ref(t) {
            return;
        }
        let roots_buf;
        let roots: &Roots = if isrs {
            v.as_roots()
        } else {
            roots_buf = self.contents_of(v);
            &roots_buf
        };
        if self.ast.vardefs[d].is_global {
            let mut reach = false;
            if let Some(gs) = self.stored_into_grow_shrink(v, roots, t, !isrs, &mut reach) {
                let msg = self.never_stored_error(gs, Self::may_point_wording(roots, gs), reach);
                self.error(at, msg);
            }
        }
        let d_depth = self.depth(Some(d));
        let d_name = self.ast.vardefs[d].name.clone();
        for a in &roots.alts {
            let Some(root) = a.root else {
                continue;
            };
            if root == self.temproot || self.depth(Some(root)) <= d_depth {
                continue;
            }
            let what = if !isrs {
                "a value holding references"
            } else if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                "a slice"
            } else {
                "a reference"
            };
            if self.is_temp(Some(root)) {
                self.error(at, format!("binding {d_name} to {what} rooted at a temporary, which does not outlive it (§9.2): a temporary lasts until the end of its statement, so bind it to a variable of its own first"));
            }
            let root_name = &self.ast.vardefs[root].name;
            self.error(at, format!("binding {d_name} to {what} rooted at {root_name}, which does not outlive it (§9.2)"));
        }
    }

    pub fn check_cycle_init(&mut self, d: VarDefId, fi: usize, calls: i32) {
        if self.frames[fi].cyclecalls == calls {
            return;
        }
        let Some(d_ty) = self.ast.vardefs[d].ty else {
            return;
        };
        if !self.needs_cycle_stack(d_ty) {
            return;
        }
        let call_line = self.frames[fi].cyclecall;
        let fn_name = self.frame_fn_name(fi);
        let d_name = &self.ast.vardefs[d].name;
        self.error_line(call_line, format!("{fn_name} calls into its recursive cycle while initializing non-fixed-size local {d_name}, which is built in place (§7.8)"));
    }

    pub fn assignable_class_check(&mut self, t: TypeId, at: NodeId) {
        let cls = self.class_of(t);
        if cls == SizeClass::Root {
            self.error(
                at,
                "a root owner cannot be assigned as a whole; assign its fields instead",
            );
        }
        let is_limited_array = match &self.ast.types[t].kind {
            TypeKind::Array { akind, .. } => *akind == ArrayKind::Limited,
            _ => false,
        };
        if cls == SizeClass::Variable && !is_limited_array {
            let ts = self.type_str(t);
            self.error(at, format!("a value of type {ts} is frozen at construction (§4.4); rebuild its container instead"));
        }
    }

    pub fn check_assigned_value(
        &mut self,
        a: NodeId,
        target: TypeId,
        arr: Option<TypeId>,
        built: &Roots,
        mut dest: Dest,
    ) -> Val {
        let (lhs, rhs) = match &self.ast.nodes[a].kind {
            NodeKind::Assign { lhs, rhs, .. } => (*lhs, *rhs),
            _ => unreachable!(),
        };
        if arr.is_some() {
            let saved_rebuilding = self.rebuilding;
            self.rebuilding = true;
            let lhs_str = self.expr_str(lhs);
            self.shrink_by_path = self.ast.nodes[lhs]
                .expr_type
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
            let saved_rhs = self.rebuild_rhs.replace((rhs, lhs));
            self.shrink_through(
                a,
                "assign",
                &lhs_str,
                built,
                target,
                ShrinkBalance::Unbalanced,
            );
            self.rebuild_rhs = saved_rhs;
            self.shrink_by_path = false;
            self.rebuilding = saved_rebuilding;
            self.note_grow(a, built, &format!("assign {lhs_str}"), Some(target));
        }
        let saved_constslot = self.constslot;
        self.constslot = true;
        let base = self.cur.growlog.len();
        let mut rhs_mut = rhs;
        dest.site = Some(lhs);
        let v = self.check_value_at(&mut rhs_mut, Some(target), dest, false);
        if let NodeKind::Assign { ref mut rhs, .. } = self.ast.nodes[a].kind {
            *rhs = rhs_mut;
        }
        self.constslot = saved_constslot;
        if arr.is_some() {
            self.rhs_rebinds_target(lhs, rhs_mut);
        }
        if arr.is_some() && !built.none() {
            let lhs_str = self.expr_str(lhs);
            self.check_grows_since(
                base,
                built,
                &format!("the value assigned to {lhs_str}"),
                Some(target),
            );
            self.check_built_uses(rhs, lhs, target, built, arr);
        }
        if v.ty
            .is_some_and(|vt| matches!(self.ast.types[vt].kind, TypeKind::Void))
            && self.reachable
        {
            self.error(a, "the right-hand side has no value");
        }
        v
    }
}
