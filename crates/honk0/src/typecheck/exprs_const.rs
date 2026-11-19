use std::collections::HashSet;

use crate::ast::*;
use crate::builtins::{BuiltinKind, lookup_builtin};
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn const_name(&mut self, id: NodeId, what: &'static str) {
        let (name, ns, expansion_error) = match &self.ast.nodes[id].kind {
            NodeKind::Ident { name, ns, .. } => (
                name.clone(),
                ns.clone(),
                self.ast.nodes[id].expansion_error.clone(),
            ),
            _ => return,
        };
        if !expansion_error.is_empty() {
            self.error(id, expansion_error);
        }
        if self.ast.nodes[id].const_global_scope {
            return;
        }
        if let Some(vd) = self.lookup_var(&name, &ns, None)
            && !self.ast.vardefs[vd].is_global
            && !self.local_integer_constant(vd)
        {
            self.error(
                id,
                format!("{what} {name} names a local variable, not a constant"),
            );
        }
        if let Some(kind) = self.scope_name_kind(&name) {
            self.error(id, format!("{what} {name} names a {kind}, not a constant"));
        }
        self.default_scope_name(&name, id, false);
    }

    pub fn const_names(&mut self, n: NodeId, what: &'static str) {
        self.const_expr_names(n, what, &mut |tc, id, w| tc.const_name(id, w));
    }

    pub fn const_names_in(&mut self, t: TypeId) {
        self.size_names(t, &mut |tc, id, w| tc.const_name(id, w));
        self.freeze_constant_sizes(t);
    }

    pub fn signature_names(
        &mut self,
        params: &[Param],
        rets: &[TypeId],
        generics: &[GenericParam],
    ) {
        for p in params {
            if let Some(pt) = p.ty {
                self.size_names(pt, &mut |tc, id, what| {
                    if let NodeKind::Ident { name, .. } = &tc.ast.nodes[id].kind {
                        for p2 in params {
                            if p2.name == *name {
                                tc.error(
                                    id,
                                    format!("{what} {name} names a parameter, not a constant"),
                                );
                            }
                        }
                    }
                });
                self.type_param_sizes(pt, generics);
            }
        }
        for &t in rets {
            self.size_names(t, &mut |tc, id, what| {
                if let NodeKind::Ident { name, .. } = &tc.ast.nodes[id].kind {
                    for p in params {
                        if p.name == *name {
                            tc.error(
                                id,
                                format!("{what} {name} names a parameter, not a constant"),
                            );
                        }
                    }
                }
            });
            self.type_param_sizes(t, generics);
        }
    }

    pub fn type_param_sizes(&mut self, t: TypeId, generics: &[GenericParam]) {
        self.size_names(t, &mut |tc, id, what| {
            if let NodeKind::Ident { name, .. } = &tc.ast.nodes[id].kind {
                for g in generics {
                    if g.name == *name {
                        tc.error(
                            id,
                            format!("{what} {name} names a type parameter, not a constant"),
                        );
                    }
                }
            }
        });
    }

    pub fn fill_count(&mut self, n: NodeId) -> i64 {
        self.const_names(n, "array fill count");
        self.const_int_or_error(n, "array fill count")
    }

    /// A global read from another global's initializer, and declared after
    /// it, has no value yet: initializers run in declaration order (§11.1).
    fn forward_global_use(&mut self, n: NodeId, g: NodeId, visiting: &HashSet<NodeId>) {
        if visiting.iter().max().is_some_and(|&cur| g > cur)
            && let Some(&def) = self.ast.nodes[g].defs.first()
        {
            self.require_assigned(def, n);
        }
    }

    pub fn const_int_value(
        &mut self,
        n: NodeId,
        v: &mut Val,
        literal: &mut bool,
        visiting: &mut HashSet<NodeId>,
        mut use_ctx: Option<&mut ConstUse>,
    ) -> bool {
        if let Some(size) = self.ast.nodes[n].const_size {
            v.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
            v.ck = ConstKind::Int;
            v.ival = size;
            v.uns = false;
            *literal = false;
            return true;
        }
        match self.ast.nodes[n].kind.clone() {
            NodeKind::IntLit { val, is_uns, .. } => {
                let fixed = self.ast.nodes[n].fixed_type;
                v.ty = Some(fixed.unwrap_or(
                    self.ast.int_types[if is_uns {
                        IntStorage::U64 as usize
                    } else {
                        IntStorage::I64 as usize
                    }],
                ));
                v.ck = ConstKind::Int;
                v.ival = val;
                v.uns = is_uns;
                *literal = fixed.is_none();
                true
            }
            NodeKind::Ident { name, ns } => {
                if visiting.is_empty()
                    && !self.ast.nodes[n].const_global_scope
                    && let Some(d) = self.lookup_var(&name, &ns, None)
                    && !self.ast.vardefs[d].is_global
                {
                    return self.local_integer_value(d, n, v, literal, use_ctx);
                }
                if visiting.is_empty()
                    && !self.ast.nodes[n].const_global_scope
                    && self.scope_name_kind(&name).is_some()
                {
                    return false;
                }
                let Some(g) = self.ast.lookup_global(&name, &ns) else {
                    return false;
                };
                let (inits, g_ty) = match &self.ast.nodes[g].kind {
                    NodeKind::VarDecl { inits, ty, .. } => (inits.clone(), *ty),
                    _ => return false,
                };
                // A `var` global and a multi-name global are rejected first.
                self.forward_global_use(n, g, visiting);
                if !visiting.insert(g) {
                    self.const_cycle_error(n, &name);
                }
                if let Some(use_ref) = use_ctx.as_deref_mut() {
                    let def0 = self.ast.nodes[g].defs[0];
                    if visiting.len() == 1 {
                        use_ref.named = Some(def0);
                    }
                    self.rely_on_constant(use_ref, def0);
                }
                let ok =
                    self.const_int_value(inits[0], v, literal, visiting, use_ctx.as_deref_mut());
                visiting.remove(&g);
                if !ok {
                    return false;
                }
                if let Some(gt) = g_ty {
                    if !is_int_t(&self.ast.types[gt]) {
                        return false;
                    }
                    let TypeKind::PrimInt(s) = self.ast.types[gt].kind else {
                        return false;
                    };
                    if v.notconst {
                        if !fits_int_storage(v.litlo, false, s) {
                            let msg = self.consts_no_fit(v, gt);
                            self.error(n, msg);
                        }
                        v.ival = wrap_storage(v.ival, s);
                        v.uns = s == IntStorage::U64 && v.ival < 0;
                        v.notconst = false;
                    }
                    if !fits_int_storage(v.ival, v.uns, s) {
                        let cs = Self::const_str(v);
                        let ts = self.type_str(gt);
                        self.error(n, format!("constant {cs} does not fit {ts}"));
                    }
                    v.ty = Some(self.ast.plain_of(gt));
                    v.uns = s == IntStorage::U64 && v.ival < 0;
                }
                *literal = false;
                true
            }
            NodeKind::Unary { op, expr: child } => {
                if op != TType::Minus && op != TType::BitNot {
                    return false;
                }
                if !self.const_int_value(child, v, literal, visiting, use_ctx.as_deref_mut()) {
                    return false;
                }
                let mut adapts = *literal;
                if let NodeKind::Ident { name, ns } = self.ast.nodes[child].kind.clone() {
                    let local = if visiting.is_empty() && !self.ast.nodes[child].const_global_scope
                    {
                        self.lookup_var(&name, &ns, None)
                            .filter(|&d| !self.ast.vardefs[d].is_global)
                    } else {
                        None
                    };
                    if let Some(d) = local {
                        adapts = self.ast.vardefs[d].const_lit;
                    } else if let Some(g) = self.ast.lookup_global(&name, &ns)
                        && let NodeKind::VarDecl { ty, .. } = &self.ast.nodes[g].kind
                    {
                        adapts = ty.is_none();
                    }
                }
                let TypeKind::PrimInt(s) = self.ast.types[v.ty.unwrap()].kind else {
                    return false;
                };
                if op == TType::Minus {
                    if v.uns && (!*literal || v.ival != i64::MIN) {
                        self.error(n, "negated constant too large for i64");
                    }
                    if !*literal && is_unsigned(s) {
                        let ts = self.type_str(v.ty.unwrap());
                        self.error(n, format!("cannot negate a value of unsigned type {ts}"));
                    }
                    if !v.uns && v.ival == i64::MIN {
                        self.error(n, "signed overflow in constant expression");
                    }
                    v.ival = (0u64.wrapping_sub(v.ival as u64)) as i64;
                    if *literal {
                        v.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
                    }
                    v.uns = false;
                    v.notconst = false;
                } else if adapts && s == IntStorage::I64 && !v.notconst && v.ival >= 0 {
                    v.notconst = true;
                    v.litlo = v.ival;
                    v.lithi = v.ival;
                    v.ival = !v.ival;
                } else {
                    v.ival = !v.ival;
                    let bits = int_bits(s);
                    if is_unsigned(s) && bits < 64 {
                        v.ival = ((v.ival as u64) & ((1u64 << bits) - 1)) as i64;
                    }
                    v.uns = s == IntStorage::U64 && v.ival < 0;
                    v.notconst = false;
                }
                let cur_s = match self.ast.types[v.ty.unwrap()].kind {
                    TypeKind::PrimInt(s) => s,
                    _ => return false,
                };
                if !fits_int_storage(v.ival, v.uns, cur_s) {
                    self.error(n, "signed overflow in constant expression");
                }
                true
            }
            NodeKind::Binary { op, lhs, rhs } => {
                match op {
                    TType::Plus
                    | TType::Minus
                    | TType::Mul
                    | TType::Div
                    | TType::Mod
                    | TType::BitAnd
                    | TType::BitOr
                    | TType::Xor
                    | TType::Shl
                    | TType::Shr => {}
                    _ => return false,
                }
                let (mut l, mut r) = (Val::default(), Val::default());
                let (mut llit, mut rlit) = (false, false);
                if !self.const_int_value(lhs, &mut l, &mut llit, visiting, use_ctx.as_deref_mut())
                    || !self.const_int_value(
                        rhs,
                        &mut r,
                        &mut rlit,
                        visiting,
                        use_ctx.as_deref_mut(),
                    )
                {
                    return false;
                }
                if op == TType::Shl || op == TType::Shr {
                    v.ty = l.ty;
                } else {
                    let mut lf = l.clone();
                    let mut rf = r.clone();
                    if !llit {
                        lf.ck = ConstKind::None;
                    }
                    if !rlit {
                        rf.ck = ConstKind::None;
                    }
                    v.ty = self.unify_numeric(
                        n,
                        op,
                        &mut lf,
                        &mut rf,
                        (l.ty.unwrap(), r.ty.unwrap()),
                        false,
                    );
                }
                let Some(v_ty) = v.ty else { return false };
                let TypeKind::PrimInt(vs) = self.ast.types[v_ty].kind else {
                    return false;
                };
                if (op == TType::Div || op == TType::Mod) && r.ival == 0 {
                    self.error(n, "constant division by zero");
                }
                if op == TType::Div && !is_unsigned(vs) && l.ival == i64::MIN && r.ival == -1 {
                    self.error(n, "constant division overflow");
                }
                self.fold_int(op, &l, &r, v, n);
                if v.ck != ConstKind::Int {
                    self.error(n, "signed overflow in constant expression");
                }
                *literal = llit && rlit;
                true
            }
            NodeKind::Dot { obj, name, .. } => {
                let Some(bd) = lookup_builtin(&name) else {
                    return false;
                };
                if bd.kind != BuiltinKind::Len && bd.kind != BuiltinKind::Cap {
                    return false;
                };
                if !matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
                    return false;
                };
                let mut extent = 0;
                if !self.const_extent(
                    obj,
                    bd.kind == BuiltinKind::Cap,
                    &mut extent,
                    visiting,
                    use_ctx,
                ) {
                    return false;
                }
                v.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
                v.ck = ConstKind::Int;
                v.ival = extent;
                v.uns = false;
                *literal = false;
                true
            }
            _ => false,
        }
    }

    pub fn const_extent(
        &mut self,
        id: NodeId,
        cap: bool,
        extent: &mut i64,
        visiting: &mut HashSet<NodeId>,
        mut use_ctx: Option<&mut ConstUse>,
    ) -> bool {
        let NodeKind::Ident { name, ns } = self.ast.nodes[id].kind.clone() else {
            return false;
        };
        if visiting.is_empty()
            && !self.ast.nodes[id].const_global_scope
            && (self
                .lookup_var(&name, &ns, None)
                .is_some_and(|d| !self.ast.vardefs[d].is_global)
                || self.scope_name_kind(&name).is_some())
        {
            return false;
        }
        let Some(g) = self.ast.lookup_global(&name, &ns) else {
            return false;
        };
        let (by_ref, names_len, inits, ty) = match &self.ast.nodes[g].kind {
            NodeKind::VarDecl {
                by_ref,
                names,
                inits,
                ty,
                ..
            } => (*by_ref, names.len(), inits.clone(), *ty),
            _ => return false,
        };
        if by_ref || self.ast.nodes[g].reusable != 0 || names_len != 1 || inits.len() > 1 {
            return false;
        }
        self.forward_global_use(id, g, visiting);
        if !visiting.insert(g) {
            self.const_cycle_error(id, &name);
        }
        if let Some(use_ref) = use_ctx.as_deref_mut()
            && visiting.len() == 1
        {
            use_ref.named = Some(self.ast.nodes[g].defs[0]);
        }
        let mut ok = false;
        let mut v = Val::default();
        let mut literal = false;
        if let Some(t) = ty {
            if let TypeKind::Array {
                akind,
                size_expr: Some(se),
                ..
            } = self.ast.types[t].kind
                && akind
                    == (if cap {
                        ArrayKind::Limited
                    } else {
                        ArrayKind::Fixed
                    })
                && self.const_int_value(se, &mut v, &mut literal, visiting, use_ctx.as_deref_mut())
            {
                *extent = v.ival;
                ok = true;
            }
        } else if !inits.is_empty() {
            let init = inits[0];
            if cap {
                if matches!(self.ast.nodes[init].kind, NodeKind::Ident { .. }) {
                    ok = self.const_extent(init, cap, extent, visiting, use_ctx.as_deref_mut());
                }
            } else if let NodeKind::ArrayLit {
                elems,
                fill_count,
                cap_expr,
                ..
            } = &self.ast.nodes[init].kind
            {
                if cap_expr.is_none() {
                    if fill_count.is_none() {
                        *extent = elems.len() as i64;
                        ok = true;
                    } else if self.const_int_value(
                        fill_count.unwrap(),
                        &mut v,
                        &mut literal,
                        visiting,
                        use_ctx.as_deref_mut(),
                    ) {
                        *extent = v.ival;
                        ok = true;
                    }
                }
            } else if let NodeKind::StrLit { val, .. } = &self.ast.nodes[init].kind {
                *extent = val.len() as i64;
                ok = true;
            } else if matches!(self.ast.nodes[init].kind, NodeKind::Ident { .. }) {
                ok = self.const_extent(init, cap, extent, visiting, use_ctx.as_deref_mut());
            }
            if ok {
                let def0 = self.ast.nodes[g].defs[0];
                self.rely_on_extent(use_ctx, def0, cap);
            }
        }
        visiting.remove(&g);
        ok
    }

    pub fn elementwise_ok(&mut self, t: TypeId) -> bool {
        let mut is_int: Option<bool> = None;
        fn rec(tc: &mut TypeCheck, t2: TypeId, is_int: &mut Option<bool>) -> bool {
            match tc.ast.types[t2].kind.clone() {
                TypeKind::PrimInt(s) => {
                    if s == IntStorage::Varint || tc.ast.types[t2].ix.is_some() {
                        return false;
                    }
                    if *is_int == Some(false) {
                        return false;
                    }
                    *is_int = Some(true);
                    true
                }
                TypeKind::PrimFloat { .. } => {
                    if *is_int == Some(true) {
                        return false;
                    }
                    *is_int = Some(false);
                    true
                }
                TypeKind::Struct { .. } => {
                    let inst = tc.get_struct_inst(t2);
                    let ftypes = tc.ast.structinsts[inst].ftypes.clone();
                    for ft_opt in ftypes {
                        if let Some(ft) = ft_opt
                            && !rec(tc, ft, is_int)
                        {
                            return false;
                        }
                    }
                    true
                }
                TypeKind::Array { akind, sub, .. } => {
                    akind == ArrayKind::Fixed && rec(tc, sub, is_int)
                }
                _ => false,
            }
        }
        (matches!(self.ast.types[t].kind, TypeKind::Struct { .. })
            || matches!(self.ast.types[t].kind, TypeKind::Array { .. }))
            && rec(self, t, &mut is_int)
    }

    pub fn unsigned_leaf(&mut self, t: TypeId) -> Option<TypeId> {
        match self.ast.types[t].kind.clone() {
            TypeKind::PrimInt(s) => {
                if is_unsigned(s) {
                    Some(t)
                } else {
                    None
                }
            }
            TypeKind::Struct { .. } => {
                let inst = self.get_struct_inst(t);
                let ftypes = self.ast.structinsts[inst].ftypes.clone();
                for ft_opt in ftypes {
                    if let Some(ft) = ft_opt
                        && let Some(leaf) = self.unsigned_leaf(ft)
                    {
                        return Some(leaf);
                    }
                }
                None
            }
            TypeKind::Array { sub, .. } => self.unsigned_leaf(sub),
            _ => None,
        }
    }

    pub fn elementwise_scalar_type(&mut self, t: TypeId) -> Option<TypeId> {
        if !self.elementwise_ok(t) {
            return None;
        }
        let mut leaf: Option<TypeId> = None;
        fn rec(tc: &mut TypeCheck, tt: TypeId, leaf: &mut Option<TypeId>) -> bool {
            match tc.ast.types[tt].kind.clone() {
                TypeKind::Struct { .. } => {
                    let inst = tc.get_struct_inst(tt);
                    let ftypes = tc.ast.structinsts[inst].ftypes.clone();
                    for ft_opt in ftypes {
                        if let Some(ft) = ft_opt
                            && !rec(tc, ft, leaf)
                        {
                            return false;
                        }
                    }
                    true
                }
                TypeKind::Array { sub, .. } => rec(tc, sub, leaf),
                _ => {
                    let cur = tt;
                    if let Some(l) = *leaf {
                        tc.top_const_eq(l, cur)
                    } else {
                        *leaf = Some(tc.load_type(cur));
                        true
                    }
                }
            }
        }
        if rec(self, t, &mut leaf) { leaf } else { None }
    }

    pub fn check_variant_const(&mut self, d: NodeId, en: EnumId) -> Val {
        let en_decl = &self.ast.enums[en];
        let name = match &self.ast.nodes[d].kind {
            NodeKind::Dot { name, .. } => name.clone(),
            _ => unreachable!(),
        };
        let line = self.ast.nodes[d].line;
        if !en_decl.generics.is_empty() {
            let en_name = &en_decl.name;
            self.error(
                d,
                format!("generic enum {en_name} needs type arguments to name a variant"),
            );
        }
        let t = self.ast.enum_of(en, Vec::new(), false, line);
        let inst = self.get_enum_inst(t);
        let found = self.ast.enums[en].variant_index(&name);
        if found.is_none() && self.ast.enums[en].broken {
            self.abandon();
        }
        let Some(found_idx) = found else {
            let en_name = &self.ast.enums[en].name;
            self.error(d, format!("enum {en_name} has no variant named {name}"));
        };
        if self.ast.enums[en].variants[found_idx].has_payload {
            let en_name = &self.ast.enums[en].name;
            self.error(d, format!("variant {en_name}.{name} has a payload; construct it with {en_name}.{name} {{ ... }}"));
        }
        self.ast.nodes[d].variant = Some(found_idx);
        self.ast.nodes[d].einst = Some(inst);
        if (!self.ast.enuminsts[inst].all_fixed || self.ast.enuminsts[inst].self_rel)
            && let TypeKind::Enum {
                ref mut varmode, ..
            } = self.ast.types[t].kind
        {
            *varmode = true;
        }
        Val {
            ty: Some(t),
            ..Default::default()
        }
    }

    /// A cycle among constants; through a length (`b.len` in an array
    /// size), a cycle among sizes (§3.3).
    fn const_cycle_error(&mut self, n: NodeId, name: &str) -> ! {
        let through_len = self.ast.nodes.iter().any(
            |m| matches!(&m.kind, NodeKind::Dot { obj, name: f, .. } if *obj == n && f == "len"),
        );
        if through_len {
            self.error(n, format!("cycle among sizes: {name}.len"));
        }
        self.error(n, format!("cycle in constant initializer: {name}"))
    }
}
