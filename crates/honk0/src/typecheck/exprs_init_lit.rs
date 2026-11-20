use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::children;
use crate::token::TType;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn init_order_store_safe(&mut self, n: NodeId, dest: TypeId) -> bool {
        if self.has_rel_ref_t(dest, true) {
            return matches!(self.ast.nodes[n].kind, NodeKind::NullLit);
        }
        let node_kind = self.ast.nodes[n].kind.clone();
        match &node_kind {
            NodeKind::Block { tail, .. } => {
                tail.is_none_or(|t| self.init_order_store_safe(t, dest))
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.init_order_store_safe(*then_b, dest)
                    && else_b.is_none_or(|eb| self.init_order_store_safe(eb, dest))
            }
            NodeKind::MatchExpr { arms, .. } => arms
                .iter()
                .all(|arm| arm.body.is_none_or(|b| self.init_order_store_safe(b, dest))),
            _ => {
                if !matches!(self.ast.types[dest].kind, TypeKind::Array { .. }) {
                    return true;
                }
                let mut from = None;
                match &self.ast.nodes[n].kind {
                    NodeKind::StrLit { .. } | NodeKind::ArrayLit { .. } => {
                        from = self.ast.nodes[n].expr_type
                    }
                    NodeKind::Ident { .. } => {
                        if let Some(vd) = self.ast.nodes[n].vdef {
                            from = self.ast.vardefs[vd].ty;
                        }
                    }
                    NodeKind::Call { .. } => {
                        let ci = self.ast.nodes[n].call_info.as_deref();
                        if let Some(dinit) = ci.and_then(|c| c.default_init) {
                            return self.init_order_store_safe(dinit, dest);
                        }
                        if let Some(spec) = ci.and_then(|c| c.spec)
                            && self.ast.fnspecs[spec].rets.len() == 1
                        {
                            from = Some(self.ast.fnspecs[spec].rets[0]);
                        }
                    }
                    NodeKind::Unary {
                        op: TType::BitAnd,
                        expr,
                    } => return self.init_order_store_safe(*expr, dest),
                    _ => {}
                }
                let Some(f_raw) = from else { return false };
                let mut f = f_raw;
                if let TypeKind::Ref { sub, .. } = self.ast.types[f].kind {
                    f = sub;
                }
                let loaded = self.load_type(f);
                self.type_eq(loaded, dest)
            }
        }
    }

    pub fn init_order_safe(
        &mut self,
        n: NodeId,
        visiting: &mut HashSet<FnSpecId>,
        callee: Option<FnSpecId>,
    ) -> bool {
        match self.ast.nodes[n].kind.clone() {
            NodeKind::IntLit { .. }
            | NodeKind::FltLit { .. }
            | NodeKind::BoolLit(_)
            | NodeKind::StrLit { .. }
            | NodeKind::NullLit
            | NodeKind::SelfRef
            | NodeKind::Ident { .. } => true,
            NodeKind::Dot { obj, .. } => {
                self.ast.nodes[n].variant.is_some() || self.init_order_safe(obj, visiting, callee)
            }
            NodeKind::Unary { op, expr } => {
                if op == TType::Minus {
                    let t = self.load_type(self.ast.nodes[expr].expr_type.unwrap());
                    if !is_int_t(&self.ast.types[t])
                        && !matches!(self.ast.types[t].kind, TypeKind::PrimFloat { .. })
                    {
                        return false;
                    }
                    if is_int_t(&self.ast.types[t])
                        && let TypeKind::PrimInt(s) = self.ast.types[t].kind
                        && !is_unsigned(s)
                    {
                        return false;
                    }
                }
                self.init_order_safe(expr, visiting, callee)
            }
            NodeKind::Binary {
                op: op_v,
                lhs: lhs_id,
                rhs: rhs_id,
            } => {
                if matches!(
                    op_v,
                    TType::AndAnd
                        | TType::OrOr
                        | TType::Eq
                        | TType::Neq
                        | TType::DotEq
                        | TType::DotNeq
                ) {
                    return self.init_order_safe(lhs_id, visiting, callee)
                        && self.init_order_safe(rhs_id, visiting, callee);
                }
                let t = self.load_type(self.ast.nodes[lhs_id].expr_type.unwrap());
                if !is_int_t(&self.ast.types[t])
                    && !matches!(
                        self.ast.types[t].kind,
                        TypeKind::PrimFloat { .. } | TypeKind::PrimBool
                    )
                {
                    return false;
                }
                if is_int_t(&self.ast.types[t]) {
                    let TypeKind::PrimInt(s) = self.ast.types[t].kind else {
                        unreachable!()
                    };
                    if op_v == TType::Div
                        || op_v == TType::Mod
                        || (!is_unsigned(s)
                            && matches!(op_v, TType::Plus | TType::Minus | TType::Mul))
                    {
                        return false;
                    }
                }
                self.init_order_safe(lhs_id, visiting, callee)
                    && self.init_order_safe(rhs_id, visiting, callee)
            }
            NodeKind::AsCast {
                expr: expr_id,
                ty: ty_id,
                unchecked: unch,
            } => {
                let from = self.load_type(self.ast.nodes[expr_id].expr_type.unwrap());
                let to = self.ast.nodes[n].to_type.unwrap_or(ty_id);
                if self.ast.types[to].ix.is_some() {
                    return false;
                }
                let lossless =
                    is_int_t(&self.ast.types[from]) && is_int_t(&self.ast.types[to]) && {
                        let TypeKind::PrimInt(fs) = self.ast.types[from].kind else {
                            unreachable!()
                        };
                        let TypeKind::PrimInt(ts) = self.ast.types[to].kind else {
                            unreachable!()
                        };
                        (is_unsigned(fs) == is_unsigned(ts) && int_bits(ts) >= int_bits(fs))
                            || (is_unsigned(fs) && !is_unsigned(ts) && int_bits(ts) > int_bits(fs))
                    };
                (unch
                    || self.ast.nodes[n].implicit
                    || matches!(self.ast.types[to].kind, TypeKind::PrimFloat { .. })
                    || lossless)
                    && self.init_order_safe(expr_id, visiting, callee)
            }
            NodeKind::Call {
                mut args, trailing, ..
            } => {
                let (default_init, sp_opt) = match self.ast.nodes[n].call_info.as_deref() {
                    Some(ci) => (ci.default_init, ci.spec),
                    None => (None, None),
                };
                if let Some(dinit) = default_init {
                    return self.init_order_safe(dinit, visiting, callee);
                }
                let Some(sp_id) = sp_opt else { return false };
                let (sp_body, sp_in_progress, sp_arg_types, sp_rets) = {
                    let sp = &self.ast.fnspecs[sp_id];
                    (
                        sp.body,
                        sp.in_progress,
                        sp.arg_types.clone(),
                        sp.rets.clone(),
                    )
                };
                if sp_body.is_none() || sp_in_progress || !visiting.insert(sp_id) {
                    return false;
                }
                if let Some(t) = trailing {
                    args.push(t);
                }
                let body = sp_body.unwrap();
                let mut ok = args.len() == sp_arg_types.len() && sp_rets.len() <= 1;
                for i in 0..args.len() {
                    if !ok {
                        break;
                    }
                    ok = self.init_order_store_safe(args[i], sp_arg_types[i])
                        && self.init_order_safe(args[i], visiting, callee);
                }
                if !sp_rets.is_empty() {
                    ok = ok && self.init_order_store_safe(body, sp_rets[0]);
                }
                ok = ok && self.init_order_safe(body, visiting, Some(sp_id));
                visiting.remove(&sp_id);
                ok
            }
            NodeKind::Return { vals, .. } => {
                let Some(callee_id) = callee else {
                    return false;
                };
                let sp_rets = self.ast.fnspecs[callee_id].rets.clone();
                if vals.len() != sp_rets.len() {
                    return false;
                }
                for (i, &v) in vals.iter().enumerate() {
                    if !self.init_order_store_safe(v, sp_rets[i])
                        || !self.init_order_safe(v, visiting, callee)
                    {
                        return false;
                    }
                }
                true
            }
            NodeKind::VarDecl { inits, .. } => {
                if callee.is_none() {
                    return false;
                }
                if inits.is_empty() {
                    return true;
                }
                let defs = self.ast.nodes[n].defs.clone();
                if inits.len() != defs.len() {
                    return false;
                }
                for (i, &init_n) in inits.iter().enumerate() {
                    let dty = self.ast.vardefs[defs[i]].ty.unwrap();
                    if !self.init_order_store_safe(init_n, dty)
                        || !self.init_order_safe(init_n, visiting, callee)
                    {
                        return false;
                    }
                }
                true
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => {
                if cap_expr.is_some()
                    || fill_count.is_some_and(|fc| {
                        !matches!(self.ast.nodes[fc].kind, NodeKind::IntLit { .. })
                    })
                {
                    return false;
                }
                let et = self.ast.nodes[n].expr_type.unwrap();
                let elem = match self.ast.types[et].kind {
                    TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => sub,
                    _ => unreachable!(),
                };
                if let Some(fv) = fill_val
                    && !self.init_order_store_safe(fv, elem)
                {
                    return false;
                }
                for e in elems {
                    if !self.init_order_store_safe(e, elem) {
                        return false;
                    }
                }
                let mut chs = Vec::new();
                children(self.ast, n, |ch| chs.push(ch));
                chs.into_iter()
                    .all(|ch| self.init_order_safe(ch, visiting, callee))
            }
            NodeKind::StructLit { inits, .. } => {
                let sinst = self.ast.nodes[n].sinst;
                let einst = self.ast.nodes[n].einst;
                let ftypes = if let Some(si) = sinst {
                    self.ast.structinsts[si].ftypes.clone()
                } else if let Some(ei) = einst {
                    let v_idx = self.ast.nodes[n].variant.unwrap();
                    self.ast.enuminsts[ei].vftypes[v_idx].clone()
                } else {
                    return false;
                };
                let f_indices = self.ast.nodes[n].field_indices.clone();
                for i in 0..inits.len() {
                    let ft = ftypes[f_indices[i]].unwrap();
                    if !self.init_order_store_safe(inits[i].val, ft) {
                        return false;
                    }
                }
                let mut chs = Vec::new();
                children(self.ast, n, |ch| chs.push(ch));
                chs.into_iter()
                    .all(|ch| self.init_order_safe(ch, visiting, callee))
            }
            NodeKind::Block { .. } | NodeKind::IfExpr { .. } | NodeKind::MatchExpr { .. } => {
                let mut chs = Vec::new();
                children(self.ast, n, |ch| chs.push(ch));
                chs.into_iter()
                    .all(|ch| self.init_order_safe(ch, visiting, callee))
            }
            _ => false,
        }
    }

    pub fn check_inits(
        &mut self,
        sl: NodeId,
        fields: &[Field],
        ftypes: &[TypeId],
        what: &str,
        selft: TypeId,
    ) -> LitDeep {
        let mut deep = LitDeep::default();
        let (mut inits, default_all) = match &self.ast.nodes[sl].kind {
            NodeKind::StructLit {
                inits, default_all, ..
            } => (inits.clone(), *default_all),
            _ => unreachable!(),
        };
        let named = !inits.is_empty() && !inits[0].name.is_empty();
        let mut got = vec![false; fields.len()];
        let mut pos = 0;
        let mut field_indices = Vec::new();
        for fi in &inits {
            let mut idx = -1isize;
            self.check_accessor_owner(fi.val, fi.accessor_owner, selft, Some(sl), fi.name_at);
            if named {
                for (i, f) in fields.iter().enumerate() {
                    if !f.is_pad && f.name == fi.name {
                        idx = i as isize;
                        break;
                    }
                }
                if idx < 0 && self.lacks_by_error(selft) {
                    self.abandon();
                }
                // An initializer the parser or a const for expansion wrote
                // has its name's position; the ones made for omitted fields
                // name a field once each.
                if idx < 0 {
                    let msg = format!("{what} has no field {}", fi.name);
                    self.error_line(fi.name_at.expect("a written initializer"), msg);
                }
                let uidx = idx as usize;
                if got[uidx] {
                    let msg = format!("duplicate initializer for field {}", fi.name);
                    self.error_line(fi.name_at.expect("a written initializer"), msg);
                }
                got[uidx] = true;
                field_indices.push(uidx);
            } else {
                while pos < fields.len() && fields[pos].is_pad {
                    pos += 1;
                }
                if pos >= fields.len() && self.lacks_by_error(selft) {
                    self.abandon();
                }
                if pos >= fields.len() {
                    self.error(fi.val, format!("too many initializers for {what}"));
                }
                got[pos] = true;
                field_indices.push(pos);
                pos += 1;
            }
        }
        if self.ast.nodes[sl].source_field_indices.is_empty() {
            self.ast.nodes[sl].source_field_indices = field_indices.clone().into();
        }
        let sourceorder = self.ast.nodes[sl].source_field_indices.clone();
        let mut ordered: Vec<Option<FieldInit>> = vec![None; fields.len()];
        for (i, &fidx) in field_indices.iter().enumerate() {
            ordered[fidx] = Some(inits[i].clone());
        }
        inits.clear();
        field_indices.clear();
        for (i, field) in fields.iter().enumerate() {
            if field.is_pad {
                continue;
            }
            let mut fi = ordered[i]
                .take()
                .unwrap_or_else(|| FieldInit::new(field.name.clone(), 0));
            fi.name = field.name.clone();
            if fi.val == 0 {
                if let Some(def_val) = field.default_val {
                    fi.val = crate::clone::clone_node(self.ast, def_val, &mut None);
                    fi.from_default = true;
                } else if is_optional(&self.ast.types[ftypes[i]]) {
                    continue;
                } else if default_all {
                    let mut why = String::new();
                    if !self.has_default(ftypes[i], &mut why) {
                        self.error(sl, format!("missing initializer for field {} of {what} (it has no declared default, and {why})", field.name));
                    }
                    fi.val = self
                        .default_value(ftypes[i], self.ast.nodes[sl].line)
                        .unwrap_or(0);
                } else if self.mentions_unknown(ftypes[i]) {
                    self.abandon();
                } else {
                    self.error(
                        sl,
                        format!(
                            "missing initializer for field {} of {what} (it has no default)",
                            field.name
                        ),
                    );
                }
            }
            inits.push(fi);
            field_indices.push(i);
        }
        self.ast.nodes[sl].field_indices = field_indices.clone().into();
        if let NodeKind::StructLit {
            inits: ref mut sl_inits,
            ..
        } = self.ast.nodes[sl].kind
        {
            *sl_inits = inits.clone();
        }
        for k in 0..inits.len() {
            let fi = &inits[k];
            let fidx = field_indices[k];
            let ft = ftypes[fidx];
            let component = if matches!(self.ast.types[selft].kind, TypeKind::Struct { .. })
                && let TypeKind::Struct { st, .. } = self.ast.types[selft].kind
                && self.ast.structs[st].is_root
                && let Some(ro) = self.rootowner
            {
                Some(self.root_component(ro, selft, fidx as i32))
            } else {
                None
            };
            let saved_dst = component
                .map(|comp| std::mem::replace(&mut self.curdst, Dest::from_var(comp, false)));
            if matches!(self.ast.nodes[fi.val].kind, NodeKind::SelfRef) {
                self.check_self_init(fi.val, ft, selft, sl);
                self.check_self_offset(fi.val, (ft, selft), fields, ftypes, fidx);
            } else {
                let saved_slot = std::mem::replace(&mut self.constslot, true);
                // Only the returned value itself moves (§4.1), never a field
                // of one being built.
                let saved_inreturn = std::mem::replace(&mut self.inreturn, false);
                let mut val_n = inits[k].val;
                let fv = if inits[k].from_default {
                    self.check_default_init(&mut val_n, ft, selft, sl, &fields[fidx])
                } else {
                    self.check_value(&mut val_n, Some(ft), false, false, false)
                };
                self.inreturn = saved_inreturn;
                inits[k].val = val_n;
                if let NodeKind::StructLit {
                    inits: ref mut sl_inits,
                    ..
                } = self.ast.nodes[sl].kind
                {
                    sl_inits[k].val = val_n;
                }
                self.constslot = saved_slot;
                self.note_lit_elem(&mut deep, val_n, &fv, Some(ft));
                if let Some(comp) = component
                    && self.holds_plain_ref(ft)
                {
                    self.note_holder_binding(comp, &fv, val_n);
                }
            }
            if let Some(saved) = saved_dst {
                self.curdst = saved;
            }
        }
        if named {
            let mut supplied = vec![false; fields.len()];
            for &idx in &sourceorder {
                if idx < supplied.len() {
                    supplied[idx] = true;
                }
            }
            let mut reorderable = vec![-1i32; fields.len()];
            // A variable stored field and every following offset depend on
            // declaration-order construction, even for pure initializers.
            let mut layout_dependent = false;
            for (i, &ft) in ftypes.iter().enumerate() {
                layout_dependent |= self.variable_stored_layout(ft);
                if layout_dependent {
                    reorderable[i] = 0;
                }
            }
            let get_init_val = |target_idx: usize| -> Option<NodeId> {
                for (i, &fidx) in field_indices.iter().enumerate() {
                    if fidx == target_idx {
                        return Some(inits[i].val);
                    }
                }
                None
            };
            for a in 0..sourceorder.len() {
                for b in a + 1..sourceorder.len() {
                    let (hi, lo) = (sourceorder[a], sourceorder[b]);
                    if hi <= lo {
                        continue;
                    }
                    let mut check_safe = |tc: &mut Self, idx: usize| -> bool {
                        if reorderable[idx] < 0 {
                            let mut vis = HashSet::new();
                            let init_val = get_init_val(idx);
                            let safe = init_val.is_some_and(|iv| {
                                tc.init_order_store_safe(iv, ftypes[idx])
                                    && tc.init_order_safe(iv, &mut vis, None)
                            });
                            reorderable[idx] = if safe { 1 } else { 0 };
                        }
                        reorderable[idx] != 0
                    };
                    let mut ok = check_safe(self, lo) && check_safe(self, hi);
                    for i in lo + 1..hi {
                        // An omitted optional with no default is `null`
                        // (§4.4): nothing runs for it.
                        if !supplied[i] && !fields[i].is_pad && get_init_val(i).is_some() {
                            ok = ok && check_safe(self, i);
                        }
                    }
                    if ok {
                        continue;
                    }
                    let lo_val = get_init_val(lo).unwrap();
                    let mut order = String::new();
                    for i in 0..fields.len() {
                        if supplied[i] {
                            if !order.is_empty() {
                                order.push_str(", ");
                            }
                            order.push_str(&fields[i].name);
                        }
                    }
                    let (lo_name, hi_name) = (&fields[lo].name, &fields[hi].name);
                    self.error(lo_val, format!("field initializers must follow declaration order: {lo_name} comes before {hi_name}; reordering may cross a side effect, runtime check, nonlocal exit, or layout dependency; supplied fields in declaration order: {order}; fields are evaluated and constructed front-to-back"));
                }
            }
        }
        deep
    }

    /// Whether `sub`, a relative reference's pointee, is the very variant
    /// the literal `sl` of ADT `selft` constructs (`E.V`, §3.9).
    fn self_variant_fits(&self, sub: TypeId, selft: TypeId, sl: NodeId) -> bool {
        let enum_of = |t: TypeId| match &self.ast.types[t].kind {
            TypeKind::Enum { en, .. } => Some(*en),
            TypeKind::Variant { adt, .. } => match &self.ast.types[*adt].kind {
                TypeKind::Enum { en, .. } => Some(*en),
                _ => None,
            },
            _ => None,
        };
        let TypeKind::Variant {
            variant: Some(v), ..
        } = self.ast.types[sub].kind
        else {
            return false;
        };
        let NodeKind::StructLit { ty, .. } = self.ast.nodes[sl].kind else {
            return false;
        };
        let lit = self.ast.nodes[sl].expr_type.unwrap_or(ty);
        let lit_variant = [lit, ty]
            .into_iter()
            .find_map(|t| match self.ast.types[t].kind {
                TypeKind::Variant {
                    variant: Some(lv), ..
                } => Some(lv),
                _ => None,
            });
        lit_variant == Some(v) && enum_of(sub).is_some() && enum_of(sub) == enum_of(selft)
    }

    pub fn check_self_init(&mut self, n: NodeId, ft: TypeId, selft: TypeId, sl: NodeId) {
        let (sub, opt, ls, pool) = match &self.ast.types[ft].kind {
            TypeKind::Ref {
                sub,
                optional,
                len_storage,
                pool,
                ..
            } => (*sub, *optional, *len_storage, *pool),
            _ => (0, false, None, None),
        };
        if ls.is_none() {
            let fts = self.type_str(ft);
            self.error(
                n,
                format!(
                    "self initializes relative-reference fields (T&<u32> and friends), not {fts}"
                ),
            );
        }
        if opt {
            let fts = self.type_str(ft);
            self.error(n, format!("self cannot initialize the optional relative reference {fts}: offset 0 is its null (§3.9)"));
        }
        if !self.type_eq(sub, selft) && !self.self_variant_fits(sub, selft, sl) {
            let (sts, fts) = (self.type_str(selft), self.type_str(ft));
            self.error(
                n,
                format!(
                    "self here is a value of type {sts}, which does not fit a field of type {fts}"
                ),
            );
        }
        let mut poolroot = Roots::default();
        if let Some(p) = pool {
            poolroot.set(Some(p), true, None, false);
            let curdst = self.curdst.clone();
            if !self.relative_destination(&poolroot, &curdst, n, true, false) {
                let (fts, pname) = (self.type_str(ft), &self.ast.vardefs[p].name);
                self.error(n, format!("self initializes {fts} only in a literal being built inside {pname} (a push, an append, an alloc, or an element store), since it stores the value's own offset in it (§3.9)"));
            }
            if self.curdst.fill {
                let (fts, pname) = (self.type_str(ft), &self.ast.vardefs[p].name);
                self.error(n, format!("self cannot initialize {fts} in a .resize fill value, which is built once and copied into every slot the resize adds, while self stores the value's own offset in {pname} (§3.9)"));
            }
        }
        if self.class_of(selft) == SizeClass::Resizable {
            let sts = self.type_str(selft);
            self.error(n, format!("self cannot be stored relative: {sts} is resizable, and a relative reference is an offset alone (§3.9)"));
        }
        self.ast.nodes[n].expr_type = Some(ft);
    }
}
