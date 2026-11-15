use std::collections::HashSet;

use crate::ast::*;
use crate::clone::{
    ExpansionArg, ExpansionClone, clone_arm, clone_field_init, clone_node, clone_tree, origin_of,
};
use crate::token::TType;

use super::diag_subst::breaks_with_value;
use super::state::*;

#[derive(Clone, Copy)]
enum Shape {
    Real(TypeId),
    Variant(TypeId, usize),
}

fn exp_arg(binding: usize, value: Option<NodeId>, ty: Option<TypeId>) -> ExpansionArg {
    ExpansionArg {
        binding,
        value,
        ty,
        owner: None,
        field: String::new(),
        variant: String::new(),
    }
}

fn resolve_shape(
    tc: &TypeCheck,
    mut s_opt: Option<Shape>,
    bindings: &[(usize, Shape)],
) -> Option<Shape> {
    let mut seen = HashSet::new();
    while let Some(Shape::Real(t)) = s_opt {
        if let TypeKind::Generic {
            expansion_binding,
            name,
            ..
        } = &tc.ast.types[t].kind
        {
            if !seen.insert(t) {
                return None;
            }
            let id = *expansion_binding;
            if id == 0 {
                s_opt = tc.lookup_binding_outer(name).map(Shape::Real);
                continue;
            }
            s_opt = bindings
                .iter()
                .rfind(|(bid, _)| *bid == id)
                .map(|(_, bs)| *bs);
        } else {
            break;
        }
    }
    if let Some(Shape::Real(t)) = s_opt
        && let TypeKind::Variant {
            adt, name, variant, ..
        } = &tc.ast.types[t].kind
        && variant.is_none()
    {
        let owner = resolve_shape(tc, Some(Shape::Real(*adt)), bindings);
        let v = owner.and_then(|ow| match ow {
            Shape::Real(ow_t) => {
                if let TypeKind::Enum { en, .. } = tc.ast.types[ow_t].kind {
                    tc.ast.enums[en].find_variant(name).map(|vi| (ow_t, vi))
                } else {
                    None
                }
            }
            Shape::Variant(..) => None,
        });
        return v.map(|(ow_t, vi)| Shape::Variant(ow_t, vi));
    }
    s_opt
}

fn walk_shape(
    x: Option<NodeId>,
    visited: &mut usize,
    bindings: &mut Vec<(usize, Shape)>,
    tc: &TypeCheck,
) -> bool {
    let Some(x) = x else {
        return false;
    };
    *visited += 1;
    if *visited > ExpansionClone::MAX_NODES {
        return false;
    }
    let node = &tc.ast.nodes[x];
    match &node.kind {
        NodeKind::IfExpr { then_b, else_b, .. } => {
            else_b.is_none()
                || walk_shape(Some(*then_b), visited, bindings, tc)
                || walk_shape(*else_b, visited, bindings, tc)
        }
        NodeKind::MatchExpr { arms, .. } => arms
            .iter()
            .any(|a| walk_shape(a.expansion.or(a.body), visited, bindings, tc)),
        NodeKind::ConstFor {
            source,
            constants,
            types,
            arms,
            ..
        } => {
            let last_binding = node.bindings.last().copied().unwrap_or(0);
            let entry = |s: Option<Shape>,
                         vis: &mut usize,
                         bnds: &mut Vec<(usize, Shape)>,
                         c: &TypeCheck|
             -> bool {
                if let Some(sh) = s {
                    bnds.push((last_binding, sh));
                }
                let res = arms
                    .iter()
                    .any(|a| walk_shape(a.expansion.or(a.body), vis, bnds, c));
                if s.is_some() {
                    bnds.pop();
                }
                res
            };

            if *source == ExpansionSource::Constants {
                return !constants.is_empty() && entry(None, visited, bindings, tc);
            }
            if *source == ExpansionSource::Types {
                for &t in types {
                    let sh = resolve_shape(tc, Some(Shape::Real(t)), bindings);
                    if entry(sh, visited, bindings, tc) {
                        return true;
                    }
                }
                return false;
            }
            let t = resolve_shape(tc, Some(Shape::Real(types[0])), bindings);
            let Some(sh) = t else {
                return false;
            };
            if *source == ExpansionSource::Fields {
                let has_fields = match sh {
                    Shape::Real(t_id) => match &tc.ast.types[t_id].kind {
                        TypeKind::Struct { st, .. } => {
                            tc.ast.structs[*st].fields.iter().any(|f| !f.is_pad)
                        }
                        TypeKind::Variant {
                            adt, variant, name, ..
                        } => {
                            if let TypeKind::Enum { en, .. } = tc.ast.types[*adt].kind {
                                let vi = variant.or_else(|| tc.ast.enums[en].find_variant(name));
                                vi.is_some_and(|v| {
                                    tc.ast.enums[en].variants[v]
                                        .fields
                                        .iter()
                                        .any(|f| !f.is_pad)
                                })
                            } else {
                                false
                            }
                        }
                        _ => false,
                    },
                    Shape::Variant(ow_t, vi) => {
                        if let TypeKind::Enum { en, .. } = tc.ast.types[ow_t].kind {
                            tc.ast.enums[en].variants[vi]
                                .fields
                                .iter()
                                .any(|f| !f.is_pad)
                        } else {
                            false
                        }
                    }
                };
                return has_fields && entry(None, visited, bindings, tc);
            }
            let enum_id = match sh {
                Shape::Real(t_id) => match &tc.ast.types[t_id].kind {
                    TypeKind::Enum { en, .. } => Some((*en, t_id)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((en, t_id)) = enum_id {
                for vi in 0..tc.ast.enums[en].variants.len() {
                    if entry(Some(Shape::Variant(t_id, vi)), visited, bindings, tc) {
                        return true;
                    }
                }
            }
            false
        }
        NodeKind::LoopExpr { body } => !breaks_with_value(tc.ast, *body),
        NodeKind::Block { tail, .. } => walk_shape(*tail, visited, bindings, tc),
        NodeKind::EarlyBlock(body) => walk_shape(Some(*body), visited, bindings, tc),
        _ => false,
    }
}

impl<'a> TypeCheck<'a> {
    pub fn is_valueless_tail(&self, n: NodeId) -> bool {
        let mut visited = 0;
        let mut bindings = Vec::new();
        walk_shape(Some(n), &mut visited, &mut bindings, self)
    }

    pub fn expansion_constant(
        &mut self,
        n: NodeId,
        visiting: &mut HashSet<NodeId>,
    ) -> Option<NodeId> {
        // An implicit conversion, or a cast of a constant: the constant has
        // the target type (§6.5).
        if let NodeKind::AsCast {
            expr: child,
            ty,
            unchecked,
        } = self.ast.nodes[n].kind
        {
            let implicit = self.ast.nodes[n].implicit;
            let ty = if implicit { ty } else { self.subst(ty) };
            let cast = !implicit && self.const_expr(child, 0);
            let to_float = matches!(self.ast.types[ty].kind, TypeKind::PrimFloat { .. });
            if let TypeKind::PrimInt(s) = self.ast.types[ty].kind
                && s != IntStorage::Varint
                && self.ast.types[ty].ix.is_none()
                && cast
            {
                let c = self.expansion_constant(child, visiting)?;
                if let NodeKind::IntLit { val, is_uns, .. } = self.ast.nodes[c].kind
                    && (unchecked || fits_int_storage(val, is_uns, s))
                {
                    let val = wrap_storage(val, s);
                    let is_uns = s == IntStorage::U64 && val < 0;
                    let attr = String::new();
                    let line = self.ast.nodes[n].line;
                    let i = self
                        .ast
                        .new_node(NodeKind::IntLit { val, attr, is_uns }, line);
                    self.ast.nodes[i].fixed_type = Some(self.ast.plain_of(ty));
                    return Some(i);
                }
                // Out of range or from a float, the cast runs where the
                // binder stands (§6.3).
                return Some(clone_tree(self.ast, n));
            }
            if implicit || (to_float && cast) {
                let is_f32 = matches!(
                    self.ast.types[ty].kind,
                    TypeKind::PrimFloat { is_f32: true }
                );
                let c = self.expansion_constant(child, visiting)?;
                let line = self.ast.nodes[n].line;
                let f = match &self.ast.nodes[c].kind {
                    NodeKind::IntLit { val, is_uns, .. } => {
                        let fval = if *is_uns {
                            *val as u64 as f64
                        } else {
                            *val as f64
                        };
                        let val = if is_f32 { (fval as f32) as f64 } else { fval };
                        let attr = String::new();
                        Some(self.ast.new_node(NodeKind::FltLit { val, attr }, line))
                    }
                    NodeKind::FltLit { val, attr } if !implicit => {
                        let val = if is_f32 { flt_at_f32(*val, attr) } else { *val };
                        let attr = attr.clone();
                        Some(self.ast.new_node(NodeKind::FltLit { val, attr }, line))
                    }
                    _ => None,
                };
                if let Some(f) = f {
                    self.ast.nodes[f].fixed_type = Some(ty);
                    return Some(f);
                }
                self.error(n, "unsupported conversion in const for constant source");
            }
        }

        let mut v = Val::default();
        let mut literal = false;
        let mut integers = HashSet::new();
        let mut use_ctx = ConstUse {
            at: n,
            what: "const for source",
            named: None,
        };
        if self.const_int_value(n, &mut v, &mut literal, &mut integers, Some(&mut use_ctx)) {
            let line = self.ast.nodes[n].line;
            if v.notconst {
                let int_lit = self.ast.new_node(
                    NodeKind::IntLit {
                        val: v.litlo,
                        attr: String::new(),
                        is_uns: false,
                    },
                    line,
                );
                return Some(self.ast.new_node(
                    NodeKind::Unary {
                        op: TType::BitNot,
                        expr: int_lit,
                    },
                    line,
                ));
            }
            let i = self.ast.new_node(
                NodeKind::IntLit {
                    val: v.ival,
                    attr: String::new(),
                    is_uns: v.uns,
                },
                line,
            );
            if let NodeKind::Ident { name, ns } = &self.ast.nodes[n].kind
                && let Some(g) = self.ast.lookup_global(name, ns)
                && let NodeKind::VarDecl { ty, .. } = &self.ast.nodes[g].kind
                && ty.is_none()
                && !self.ast.nodes[g].defs.is_empty()
                && self.ast.vardefs[self.ast.nodes[g].defs[0]].const_lit
            {
                literal = true;
            }
            if !literal {
                self.ast.nodes[i].fixed_type = v.ty;
            }
            return Some(i);
        }

        if matches!(
            self.ast.nodes[n].kind,
            NodeKind::StrLit { .. } | NodeKind::BoolLit(_) | NodeKind::FltLit { .. }
        ) {
            return Some(clone_tree(self.ast, n));
        }

        // A negated float literal, or a negated cast of one (§6.5).
        if let NodeKind::Unary {
            op: TType::Minus,
            expr: child,
        } = self.ast.nodes[n].kind
        {
            let c = match self.ast.nodes[child].kind {
                NodeKind::FltLit { .. } => Some(child),
                NodeKind::AsCast { expr, .. }
                    if !self.ast.nodes[child].implicit && self.const_expr(expr, 0) =>
                {
                    self.expansion_constant(child, visiting)
                }
                _ => None,
            };
            if let Some(c) = c
                && let NodeKind::FltLit { val, attr } = &self.ast.nodes[c].kind
            {
                let line = self.ast.nodes[n].line;
                // The text keeps the literal's value at f32 (§6.3).
                let attr = if attr.is_empty() {
                    String::new()
                } else {
                    format!("-{attr}")
                };
                let fixed = self.ast.nodes[c].fixed_type;
                let f = self
                    .ast
                    .new_node(NodeKind::FltLit { val: -val, attr }, line);
                self.ast.nodes[f].fixed_type = fixed;
                return Some(f);
            }
        }

        'named: {
            if let NodeKind::Ident { name, ns } = &self.ast.nodes[n].kind {
                let (name, ns) = (name.clone(), ns.clone());
                if let Some(g) = self.ast.lookup_global(&name, &ns) {
                    let (is_var, inits, defs, g_ty) = match &self.ast.nodes[g].kind {
                        NodeKind::VarDecl {
                            is_var, inits, ty, ..
                        } => (*is_var, inits.clone(), self.ast.nodes[g].defs.clone(), *ty),
                        _ => unreachable!(),
                    };
                    if !is_var && inits.len() == 1 && !defs.is_empty() {
                        if !visiting.insert(g) {
                            self.error(n, "cycle in const for constant initializer");
                        }
                        // A non-scalar named constant is listed by its name, and
                        // float arithmetic makes no named constant (§3.1).
                        if matches!(
                            self.ast.nodes[inits[0]].kind,
                            NodeKind::ArrayLit { .. } | NodeKind::StructLit { .. }
                        ) && self.const_expr(inits[0], 0)
                        {
                            visiting.remove(&g);
                            return Some(clone_tree(self.ast, n));
                        }
                        if self.float_arith(inits[0]) {
                            break 'named;
                        }
                        use_ctx.named = Some(defs[0]);
                        self.rely_on_constant(&mut use_ctx, defs[0]);
                        let mut c = self.expansion_constant(inits[0], visiting)?;
                        visiting.remove(&g);
                        let t = self.ast.vardefs[defs[0]].ty.or(g_ty);
                        let is_flt_t = t.is_some_and(|tv| {
                            matches!(self.ast.types[tv].kind, TypeKind::PrimFloat { .. })
                        });
                        if is_flt_t {
                            let t_val = t.unwrap();
                            if let NodeKind::IntLit { val, is_uns, .. } = self.ast.nodes[c].kind {
                                let fval = if is_uns {
                                    val as u64 as f64
                                } else {
                                    val as f64
                                };
                                let line = self.ast.nodes[n].line;
                                c = self.ast.new_node(
                                    NodeKind::FltLit {
                                        val: fval,
                                        attr: String::new(),
                                    },
                                    line,
                                );
                            }
                            if matches!(self.ast.nodes[c].kind, NodeKind::FltLit { .. }) {
                                if g_ty.is_some() || !self.ast.vardefs[defs[0]].const_lit {
                                    let plain_t = self.ast.plain_of(t_val);
                                    self.ast.nodes[c].fixed_type = Some(plain_t);
                                }
                                if matches!(
                                    self.ast.types[t_val].kind,
                                    TypeKind::PrimFloat { is_f32: true }
                                ) && let NodeKind::FltLit {
                                    ref mut val,
                                    ref attr,
                                } = self.ast.nodes[c].kind
                                {
                                    *val = flt_at_f32(*val, attr);
                                }
                                return Some(c);
                            }
                            self.error(n, "const for named floating constant requires a numeric constant initializer");
                        }
                        if matches!(self.ast.nodes[c].kind, NodeKind::FltLit { .. }) && t.is_none()
                        {
                            return Some(c);
                        }
                        if matches!(self.ast.nodes[c].kind, NodeKind::BoolLit(_))
                            && (t.is_none()
                                || matches!(self.ast.types[t.unwrap()].kind, TypeKind::PrimBool))
                        {
                            return Some(c);
                        }
                        if matches!(self.ast.nodes[c].kind, NodeKind::StrLit { .. }) {
                            let ok = t.is_none()
                                || (matches!(self.ast.types[t.unwrap()].kind, TypeKind::Slice { sub } if is_u8(&self.ast.types[sub])));
                            if ok {
                                return Some(c);
                            }
                        }
                    }
                }
            }
        }
        self.error(n, "const for source requires a scalar or string constant, or supported integer constant expression");
    }

    pub fn expand_const_for<F: FnMut(&mut Self, &mut ExpansionClone)>(
        &mut self,
        cf: NodeId,
        mut emit: F,
    ) {
        let (source, constants, raw_types, line, cf_trace, bindings, source_at) =
            match &self.ast.nodes[cf].kind {
                NodeKind::ConstFor {
                    source,
                    source_at,
                    constants,
                    types,
                    ..
                } => (
                    *source,
                    constants.clone(),
                    types.clone(),
                    self.ast.nodes[cf].line,
                    self.ast.nodes[cf].expansion_trace.clone(),
                    self.ast.nodes[cf].bindings.clone(),
                    *source_at,
                ),
                _ => unreachable!(),
            };

        let mut entries: Vec<Vec<ExpansionArg>> = Vec::new();
        let mut descriptions: Vec<String> = Vec::new();

        if source == ExpansionSource::Constants {
            for (i, &n) in constants.iter().enumerate() {
                self.const_names(n, "const for source");
                let mut visiting = HashSet::new();
                let value = self.expansion_constant(n, &mut visiting);
                entries.push(vec![exp_arg(bindings[0], value, None)]);
                descriptions.push(format!("constant entry {} ({})", i + 1, self.expr_str(n)));
            }
        } else {
            let mut types = Vec::new();
            for raw in raw_types {
                self.const_names_in(raw);
                let t = self.subst(raw);
                if self.has_generics(t) {
                    self.error(
                        cf,
                        format!(
                            "const for source requires a concrete type, got {}",
                            self.type_str(t)
                        ),
                    );
                }
                if source == ExpansionSource::Fields
                    && !matches!(
                        self.ast.types[t].kind,
                        TypeKind::Struct { .. } | TypeKind::Variant { .. }
                    )
                {
                    self.error_line(
                        source_at,
                        format!(
                            "fields requires a concrete struct or variant type, got {}",
                            self.type_str(t)
                        ),
                    );
                }
                let plain_t = self.ast.plain_of(t);
                if source == ExpansionSource::Variants
                    && !matches!(self.ast.types[plain_t].kind, TypeKind::Enum { .. })
                {
                    self.error_line(
                        source_at,
                        format!(
                            "variants requires a concrete ADT type, got {}",
                            self.type_str(t)
                        ),
                    );
                }
                if !matches!(self.ast.types[t].kind, TypeKind::Fn { .. }) {
                    self.validate_type(t, line, ValidPos::Pointee);
                }
                types.push(t);
            }

            if source == ExpansionSource::Fields {
                let t = self.ast.plain_of(types[0]);
                let fields = match &self.ast.types[t].kind {
                    TypeKind::Variant {
                        adt, variant, name, ..
                    } => {
                        let en_id = match self.ast.types[*adt].kind {
                            TypeKind::Enum { en, .. } => en,
                            _ => unreachable!(),
                        };
                        let vi = variant
                            .unwrap_or_else(|| self.ast.enums[en_id].find_variant(name).unwrap());
                        self.ast.enums[en_id].variants[vi].fields.clone()
                    }
                    _ => {
                        let inst = self.get_struct_inst(t);
                        self.ast.structs[self.ast.structinsts[inst].st]
                            .fields
                            .clone()
                    }
                };
                for f in fields {
                    if f.is_pad {
                        continue;
                    }
                    let name_lit = self.ast.new_node(
                        NodeKind::StrLit {
                            val: f.name.as_bytes().to_vec(),
                            multiline: false,
                        },
                        line,
                    );
                    let mut arg1 = exp_arg(bindings[1], None, None);
                    arg1.owner = Some(t);
                    arg1.field = f.name.clone();
                    entries.push(vec![exp_arg(bindings[0], Some(name_lit), None), arg1]);
                    descriptions.push(format!("field {}.{}", self.type_str(t), f.name));
                }
            } else if source == ExpansionSource::Variants {
                let t = self.ast.plain_of(types[0]);
                let en_id = match self.ast.types[t].kind {
                    TypeKind::Enum { en, .. } => en,
                    _ => unreachable!(),
                };
                let variants = self.ast.enums[en_id].variants.clone();
                for (v_idx, v) in variants.iter().enumerate() {
                    let vt = self.ast.variant_type_of(t, v_idx, line);
                    let value = if v.fields.iter().all(|f| f.is_pad) {
                        Some(self.ast.new_node(
                            NodeKind::StructLit {
                                ty: vt,
                                inits: Vec::new(),
                                default_all: false,
                            },
                            line,
                        ))
                    } else {
                        None
                    };
                    let name_lit = self.ast.new_node(
                        NodeKind::StrLit {
                            val: v.name.as_bytes().to_vec(),
                            multiline: false,
                        },
                        line,
                    );
                    let mut arg1 = exp_arg(bindings[1], value, Some(vt));
                    arg1.variant = v.name.clone();
                    entries.push(vec![exp_arg(bindings[0], Some(name_lit), None), arg1]);
                    descriptions.push(format!("variant {}.{}", self.type_str(t), v.name));
                }
            } else {
                for t in types {
                    entries.push(vec![exp_arg(bindings[0], None, Some(t))]);
                    descriptions.push(format!("type {}", self.type_str(t)));
                }
            }
        }

        for (i, entry_args) in entries.into_iter().enumerate() {
            let trace_str = format!(
                "\n  in const for {} at {}{}",
                descriptions[i],
                self.where_line(line),
                cf_trace
            );
            let mut ctx = ExpansionClone::new(trace_str);
            ctx.args = entry_args;
            ctx.size = self.expansionsize;
            emit(self, &mut ctx);
            self.expansionsize = ctx.size;
            if let Some((err_line, msg)) = ctx.pending_error.take() {
                let chain = self.chain(&ctx.trace);
                self.error_in(crate::diag::DiagLoc::from(err_line), msg, chain);
            }
        }
    }

    pub fn expand_statements(&mut self, cf: NodeId) -> NodeId {
        let (line, cf_orig, cf_trace, body_opt) = {
            let node = &self.ast.nodes[cf];
            (
                node.line,
                origin_of(self.ast, cf),
                node.expansion_trace.clone(),
                match &node.kind {
                    NodeKind::ConstFor { body, .. } => *body,
                    _ => unreachable!(),
                },
            )
        };
        let body_id = body_opt.unwrap();
        let out = self.ast.new_node(
            NodeKind::Block {
                stmts: Vec::new(),
                tail: None,
                broken_at: -1,
            },
            line,
        );
        self.ast.nodes[out].origin = Some(cf_orig);
        self.ast.nodes[out].expansion_trace = cf_trace;
        self.expand_const_for(cf, |tc, ctx| {
            let mut exp_opt = Some(ctx);
            let cloned_body = clone_node(tc.ast, body_id, &mut exp_opt);
            tc.ast.nodes[cloned_body].expansion_boundary = true;
            if let NodeKind::Block { ref mut stmts, .. } = tc.ast.nodes[out].kind {
                stmts.push(cloned_body);
            }
        });
        out
    }

    pub fn expand_arms(&mut self, arms: &mut Vec<MatchArm>) {
        if !arms.iter().any(|a| a.expansion.is_some()) {
            return;
        }
        let mut flat = Vec::new();
        let old_arms = std::mem::take(arms);
        for arm in old_arms {
            let is_cf = arm
                .expansion
                .is_some_and(|exp| matches!(self.ast.nodes[exp].kind, NodeKind::ConstFor { .. }));
            if is_cf {
                let exp_node = arm.expansion.unwrap();
                let cf_arms = match &self.ast.nodes[exp_node].kind {
                    NodeKind::ConstFor { arms, .. } => arms.clone(),
                    _ => unreachable!(),
                };
                let mut generated = Vec::new();
                self.expand_const_for(exp_node, |tc, ctx| {
                    for a in &cf_arms {
                        let mut exp_opt = Some(&mut *ctx);
                        let mut cloned = clone_arm(tc.ast, a, &mut exp_opt);
                        cloned.generated = true;
                        generated.push(cloned);
                    }
                });
                self.expand_arms(&mut generated);
                flat.extend(generated);
            } else {
                flat.push(arm);
            }
        }
        *arms = flat;
    }

    pub fn expand_initializers(&mut self, inits: &mut Vec<FieldInit>) {
        if !inits
            .iter()
            .any(|fi| matches!(self.ast.nodes[fi.val].kind, NodeKind::ConstFor { .. }))
        {
            return;
        }
        let mut flat = Vec::new();
        let old_inits = std::mem::take(inits);
        for fi in old_inits {
            if matches!(self.ast.nodes[fi.val].kind, NodeKind::ConstFor { .. }) {
                let cf_node = fi.val;
                let cf_inits = match &self.ast.nodes[cf_node].kind {
                    NodeKind::ConstFor { inits, .. } => inits.clone(),
                    _ => unreachable!(),
                };
                let mut generated = Vec::new();
                self.expand_const_for(cf_node, |tc, ctx| {
                    for entry in &cf_inits {
                        let mut exp_opt = Some(&mut *ctx);
                        let cloned = clone_field_init(tc.ast, entry, &mut exp_opt);
                        generated.push(cloned);
                    }
                });
                self.expand_initializers(&mut generated);
                flat.extend(generated);
            } else {
                flat.push(fi);
            }
        }
        *inits = flat;
    }
}
