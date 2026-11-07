use crate::ast::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn pending_array(&mut self, l: Line) -> TypeId {
        let void_t = self.ast.new_type(TypeKind::Void, l);
        self.ast.array_of(void_t, ArrayKind::Grow, l, -1)
    }

    pub fn is_pending_array(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|tid| match self.ast.types[tid].kind {
            TypeKind::Array { akind, sub, .. } => {
                akind == ArrayKind::Grow && matches!(self.ast.types[sub].kind, TypeKind::Void)
            }
            _ => false,
        })
    }

    pub fn is_untyped_empty_array(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|tid| match self.ast.types[tid].kind {
            TypeKind::Array { akind, sub, .. } => {
                akind == ArrayKind::Fixed && matches!(self.ast.types[sub].kind, TypeKind::Void)
            }
            _ => false,
        })
    }

    pub fn no_untyped_empty_array(&mut self, v: &Val, at: NodeId, use_what: &str) {
        if self.is_untyped_empty_array(v.ty) {
            self.error(
                at,
                format!("cannot infer the element type of []: {use_what} gives it none (§4.2)"),
            );
        }
    }

    pub fn pending_elem_from(&mut self, av: &Val, at: NodeId) -> TypeId {
        let av_ty = av.ty.unwrap_or(self.ast.void_type);
        if av.emptyarr
            || av.isnull
            || matches!(self.ast.types[av_ty].kind, TypeKind::Void)
            || av_ty == self.fntype
        {
            self.error(
                at,
                "cannot infer the element type of this array from this value",
            );
        }
        if av.strlit {
            let u8_t = self.ast.int_types[IntStorage::U8 as usize];
            return self
                .ast
                .array_of(u8_t, ArrayKind::Var, self.ast.nodes[at].line, -1);
        }
        av_ty
    }

    pub fn pending_elem_from_seq(&mut self, av: &Val, at: NodeId) -> TypeId {
        let mut elem = None;
        if let Some(t) = av.ty {
            match self.ast.types[t].kind {
                TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => elem = Some(sub),
                _ => {}
            }
        }
        if av.strlit {
            elem = Some(self.ast.int_types[IntStorage::U8 as usize]);
        }
        let Some(elem_t) = elem else {
            self.error(
                at,
                "cannot infer the element type of this array from this value",
            );
        };
        if av.emptyarr {
            self.error(
                at,
                "cannot infer the element type of this array from this value",
            );
        }
        elem_t
    }

    pub fn complete_pending(&mut self, arrt: TypeId, elem: TypeId, l: Line) {
        self.ast.set_type_array_sub(arrt, elem);
        self.validate_type(arrt, l, ValidPos::Local as i32);
        if let Some(&pv) = self.pendingpools.get(&arrt)
            && self.class_of(elem) != SizeClass::Fixed
        {
            let kw = if self.ast.vardefs[pv].reusable == RU_SLICES {
                "reusable[]"
            } else {
                "reusable"
            };
            let (vn, ts) = (&self.ast.vardefs[pv].name, self.type_str(arrt));
            self.error_line(l, format!("{kw} applies to grow-only arrays of fixed-size elements (§5.4), and this makes {vn} a {ts}"));
        }
    }

    pub fn require_complete(&mut self, t: TypeId, l: Line) {
        if self.is_pending_array(Some(t)) {
            self.error_line(l, "the element type of this array is not known yet (it was declared with `= []`): push or append into it first, or annotate the declaration");
        }
    }

    pub fn validate_type(&mut self, t: TypeId, l: Line, pos: impl Into<i32>) {
        let pos = pos.into();
        let written = |tc: &Self, ty: TypeId| {
            // Report at the type as written when it is on the declaration's line.
            let tl = tc.ast.types[ty].line;
            if tl.col > 0 && tl.line == l.line && tl.file_idx == l.file_idx {
                tl
            } else {
                l
            }
        };
        match self.ast.types[t].kind.clone() {
            TypeKind::Generic { opaque, name, .. } => {
                if opaque {
                    return;
                }
                self.error_line(written(self, t), format!("unknown type: {name}"));
            }
            TypeKind::Unresolved { .. } => panic!("unresolved type in validate_type"),
            TypeKind::PrimInt(s) => {
                let compound = pos == ValidPos::Field as i32
                    || pos == ValidPos::Elem as i32
                    || pos == ValidPos::Pointee as i32;
                if s == IntStorage::Varint && !compound {
                    self.error_line(
                        written(self, t),
                        "varint is a storage type: only fields and array elements",
                    );
                }
                return;
            }
            TypeKind::PrimFloat { .. } | TypeKind::PrimBool => return,
            TypeKind::Void => self.error_line(l, "expression has no value here"),
            TypeKind::Fn { .. } => self.error_line(
                l,
                "function value types are compile-time only and cannot be stored",
            ),
            TypeKind::Struct { st, .. } => {
                if self.ast.structs[st].is_root
                    && pos != ValidPos::Local as i32
                    && pos != ValidPos::Global as i32
                    && pos != ValidPos::Pointee as i32
                {
                    let ts = self.type_str(t);
                    let detail = if pos == ValidPos::Param as i32 {
                        "pass it by reference instead"
                    } else if pos == ValidPos::Ret as i32 {
                        "return a reference instead"
                    } else {
                        "nested root owners are not supported"
                    };
                    self.error_line(l, format!("root struct {ts} can only be owned by a local or global variable; {detail}"));
                }
                self.get_struct_inst(t);
                return;
            }
            TypeKind::Enum { en, varmode, .. } => {
                let saved = self.inst_site.replace(written(self, t));
                let inst_id = self.get_enum_inst(t);
                self.inst_site = saved;
                let inst = &self.ast.enuminsts[inst_id];
                let en_name = &self.ast.enums[en].name;
                if !inst.validated && !varmode {
                    self.error_line(l, format!("enum {en_name} contains itself by value"));
                }
                if inst.validated && !varmode && !inst.all_fixed {
                    self.error_line(l, format!("enum {en_name} has non-fixed-size payloads and can only be used in variable mode ({en_name}..)"));
                }
                if inst.validated && !varmode && inst.self_rel {
                    self.error_line(l, format!("enum {en_name} has payloads holding self-relative references, which a copy does not keep (§3.9), and a fixed-mode {en_name} binds its payloads only by value (§3.5): use it in variable mode ({en_name}..), whose payloads bind by reference, or make the references `in pool`"));
                }
                return;
            }
            TypeKind::Variant { adt, name, variant } => {
                if !matches!(self.ast.types[adt].kind, TypeKind::Enum { .. }) {
                    let ts = self.type_str(adt);
                    // At the type the variant is named on.
                    let at = self.ast.types[adt].line;
                    let at = if at.line > 0 { at } else { l };
                    self.error_line(at, format!("variant type of non-ADT type {ts}"));
                }
                let inst_id = self.get_enum_inst(adt);
                if !self.ast.enuminsts[inst_id].validated {
                    let vi = variant.unwrap_or(0);
                    if vi < self.ast.enuminsts[inst_id].vbuilt.len()
                        && self.ast.enuminsts[inst_id].vbuilt[vi] == 1
                    {
                        let en = self.ast.enuminsts[inst_id].en;
                        let en_name = &self.ast.enums[en].name;
                        self.error_line(
                            written(self, adt),
                            format!("variant {en_name}.{name} contains itself by value"),
                        );
                    }
                    self.build_variant(inst_id, vi);
                }
            }
            TypeKind::Array {
                akind,
                sub,
                size_expr,
                ..
            } => {
                self.require_complete(t, l);
                self.validate_type(sub, l, ValidPos::Elem as i32);
                let ec = self.class_of(sub);
                match akind {
                    ArrayKind::Fixed => {
                        self.array_size(t);
                        if ec != SizeClass::Fixed {
                            let ts = self.type_str(sub);
                            self.error_line(
                                l,
                                format!("fixed array elements must be fixed-size: {ts}"),
                            );
                        }
                    }
                    ArrayKind::Limited => {
                        if size_expr.is_some() {
                            self.array_size(t);
                        }
                        if ec != SizeClass::Fixed {
                            let ts = self.type_str(sub);
                            self.error_line(
                                l,
                                format!("limited array elements must be fixed-size: {ts}"),
                            );
                        }
                    }
                    ArrayKind::GrowShrink => {
                        if ec != SizeClass::Fixed {
                            let ts = self.type_str(sub);
                            self.error_line(
                                l,
                                format!("grow-shrink array elements must be fixed-size: {ts}"),
                            );
                        }
                    }
                    ArrayKind::Var | ArrayKind::Grow => {
                        if ec == SizeClass::Resizable {
                            let ts = self.type_str(sub);
                            self.error_line(
                                l,
                                format!("array elements may not be resizable: {ts}"),
                            );
                        }
                    }
                }
            }
            TypeKind::Slice { .. } | TypeKind::Ref { .. } => {
                if self.typesbuilding > 0 {
                    self.laterpointees.push(LaterPointee {
                        t,
                        l,
                        chain: self.typechain.clone(),
                    });
                } else {
                    self.validate_pointee(t, l);
                }
                return;
            }
            TypeKind::Refined { base, .. } => {
                self.validate_type(base, l, pos);
                return;
            }
        }
        if pos == ValidPos::Elem as i32 {
            // Where the element type as written starts.
            let mut b = t;
            while let TypeKind::Array { sub, .. }
            | TypeKind::Slice { sub }
            | TypeKind::Ref { sub, .. } = self.ast.types[b].kind
            {
                b = sub;
            }
            let bl = self.ast.types[b].line;
            let on_decl = |x: Line| x.line == l.line && x.file_idx == l.file_idx;
            let tl = self.ast.types[t].line;
            // A specialization's element is where the declaration writes it.
            let at = if bl.line > 0 && (on_decl(bl) || on_decl(tl) || l.col == 0) {
                self.name_start(bl).unwrap_or(bl)
            } else if bl.line == 0 {
                self.name_start(tl).unwrap_or(l)
            } else {
                self.name_start(l).unwrap_or(l)
            };
            self.no_zero_size_element(t, at);
        }
    }

    pub fn validate_pointee(&mut self, t: TypeId, l: Line) {
        if let TypeKind::Slice { sub } = self.ast.types[t].kind {
            self.validate_type(sub, l, ValidPos::Elem as i32);
            return;
        }
        if let TypeKind::Ref {
            pool,
            sub,
            len_storage,
            ..
        } = self.ast.types[t].kind
        {
            if let Some(pool_var) = pool
                && self.ast.vardefs[pool_var].ty.is_some()
                && !self.has_generics(sub)
            {
                self.validate_pool(t);
            }
            self.validate_type(sub, l, ValidPos::Pointee as i32);
            if len_storage.is_some() && self.class_of(sub) == SizeClass::Root {
                self.error_line(
                    l,
                    "root struct references must be plain references, not relative references",
                );
            }
        }
    }

    pub fn grow_u8_array(&mut self, l: Line) -> TypeId {
        let u8_t = self.ast.int_types[IntStorage::U8 as usize];
        self.ast.array_of(u8_t, ArrayKind::Grow, l, -1)
    }

    pub fn load_type(&mut self, t: TypeId) -> TypeId {
        if let TypeKind::PrimInt(IntStorage::Varint) = self.ast.types[t].kind {
            return self.ast.int_types[IntStorage::I64 as usize];
        }
        if self.ast.types[t].cq && !crate::ast::types::is_ref_or_slice(&self.ast.types[t]) {
            return self.ast.plain_of(t);
        }
        if crate::ast::types::is_rel_ref(&self.ast.types[t]) {
            let (sub, optional, line, cq) = match &self.ast.types[t].kind {
                TypeKind::Ref { sub, optional, .. } => (
                    *sub,
                    *optional,
                    self.ast.types[t].line,
                    self.ast.types[t].cq,
                ),
                _ => unreachable!(),
            };
            let r = self.ast.ref_to(sub, line, optional);
            return if cq { self.ast.const_of(r) } else { r };
        }
        t
    }

    pub fn loaded_type_eq(&mut self, t: TypeId, of: TypeId) -> bool {
        let lt = self.load_type(t);
        self.type_eq(lt, of)
    }

    pub fn value_type(&mut self, t: TypeId) -> TypeId {
        if crate::ast::types::is_rel_ref(&self.ast.types[t]) {
            self.load_type(t)
        } else {
            t
        }
    }

    pub fn decl_type(&mut self, t: TypeId, s: TypeId) -> TypeId {
        if crate::ast::types::is_rel_ref(&self.ast.types[t]) {
            s
        } else {
            self.value_type(s)
        }
    }

    pub fn implicit_int(from: IntStorage, to: IntStorage) -> bool {
        if from == IntStorage::Varint || to == IntStorage::Varint {
            return false;
        }
        if from == to {
            return true;
        }
        if crate::ast::types::int_bits(from) >= crate::ast::types::int_bits(to) {
            return false;
        }
        if crate::ast::types::is_unsigned(to) {
            crate::ast::types::is_unsigned(from)
        } else {
            true
        }
    }

    pub fn check_int_any(&mut self, n: NodeId) -> Val {
        let v = self.operand(n);
        if !v
            .ty
            .is_some_and(|t| crate::ast::types::is_int_t(&self.ast.types[t]))
        {
            let ts =
                v.ty.map_or_else(|| "an unresolved type".to_string(), |t| self.type_str(t));
            self.error(n, format!("an integer is expected here, got {ts}"));
        }
        v
    }

    pub fn has_rel_ref_t(&mut self, t: TypeId, inpool: bool) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Ref {
                len_storage, pool, ..
            } => len_storage.is_some() && (inpool || pool.is_none()),
            TypeKind::Array { sub, .. } => {
                let sub = *sub;
                self.has_rel_ref_t(sub, inpool)
            }
            _ => {
                let runs = self.field_type_runs(t);
                runs.into_iter().any(|run| {
                    run.into_iter()
                        .flatten()
                        .any(|ft| self.has_rel_ref_t(ft, inpool))
                })
            }
        }
    }

    pub fn built_where_received(&mut self, n: NodeId, result: usize) -> bool {
        if let Some(et) = self.ast.nodes[n].expr_type
            && matches!(self.ast.types[et].kind, TypeKind::Void)
        {
            return true;
        }
        match self.ast.nodes[n].kind.clone() {
            NodeKind::Block { tail, .. } => {
                tail.is_none_or(|t| self.built_where_received(t, result))
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.built_where_received(then_b, result)
                    && else_b.is_none_or(|eb| self.built_where_received(eb, result))
            }
            NodeKind::MatchExpr { arms, .. } => arms
                .iter()
                .all(|a| a.body.is_none_or(|b| self.built_where_received(b, result))),
            NodeKind::LoopExpr { .. } => {
                let breaks = self.ast.nodes[n].breaks.clone();
                breaks.iter().all(|&b| match self.ast.nodes[b].kind {
                    NodeKind::Break(val) => {
                        val.is_none_or(|v| self.built_where_received(v, result))
                    }
                    _ => true,
                })
            }
            NodeKind::EarlyBlock(body) => {
                let breaks = self.ast.nodes[n].breaks.clone();
                let breaks_ok = breaks.iter().all(|&b| match self.ast.nodes[b].kind {
                    NodeKind::Break(val) => {
                        val.is_none_or(|v| self.built_where_received(v, result))
                    }
                    _ => true,
                });
                let tail_ok = match &self.ast.nodes[body].kind {
                    NodeKind::Block { tail: Some(t), .. } => self.built_where_received(*t, result),
                    _ => true,
                };
                breaks_ok && tail_ok
            }
            NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. } => true,
            NodeKind::Dot { .. } => self.ast.nodes[n].variant.is_some(),
            NodeKind::Call { .. } => {
                if let Some(ci) = &self.ast.nodes[n].call_info {
                    if ci.builtin == crate::builtins::BuiltinKind::Default as i32 {
                        return true;
                    }
                    if let Some(tail) = ci.fv_body
                        && result == 0
                    {
                        let tail_node = match &self.ast.nodes[tail].kind {
                            NodeKind::Block { tail: Some(t), .. } => *t,
                            _ => tail,
                        };
                        return self.built_where_received(tail_node, 0);
                    }
                    if ci.builtin < 0
                        && result < ci.ret_types.len()
                        && !crate::ast::types::is_ref_or_slice(
                            &self.ast.types[ci.ret_types[result]],
                        )
                    {
                        let user = |tc: &TypeCheck, sp_opt: Option<FnSpecId>| -> bool {
                            sp_opt.is_some_and(|sp| {
                                !tc.ast.functions[tc.ast.fnspecs[sp].sf].is_extern
                            })
                        };
                        return if ci.dispatch.is_empty() {
                            user(self, ci.spec)
                        } else {
                            ci.dispatch.iter().all(|&sp| user(self, Some(sp)))
                        };
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub fn no_rel_ref_copy(
        &mut self,
        n: NodeId,
        t: TypeId,
        result: usize,
        bind: Option<NodeId>,
        src: Option<&Val>,
    ) {
        if !self.reachable
            || crate::ast::types::is_ref_or_slice(&self.ast.types[t])
            || !self.has_rel_ref_t(t, false)
            || self.built_where_received(n, result)
        {
            return;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. })
            && self.retvalnode == Some(n)
            && self.allow_named_result(n, t)
        {
            return;
        }
        let ts = self.type_str(t);
        let mut msg = format!(
            "copying a value of type {ts}, which contains self-relative references, is not supported; construct it in place"
        );
        let refcall = self.ast.nodes[n].call_info.as_ref().is_some_and(|ci| {
            result < ci.ret_types.len()
                && crate::ast::types::is_plain_ref(&self.ast.types[ci.ret_types[result]])
        });
        let path = matches!(
            self.ast.nodes[n].kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
        );
        if let (Some(b_node), Some(s)) = (bind, src)
            && ((path && (s.lvalue || s.pointee)) || refcall)
            && let NodeKind::VarDecl {
                is_var,
                names,
                inits,
                ..
            } = &self.ast.nodes[b_node].kind
        {
            let mut name_list = Vec::new();
            for (i, name) in names.iter().enumerate() {
                if inits.len() == 1 || inits.get(i) == Some(&n) {
                    name_list.push(name.as_str());
                }
            }
            let names_str = name_list.join(", ");
            let kw = if *is_var { "var " } else { "let " };
            let es = self.expr_str(n);
            msg.push_str(&format!(
                ", or bind a reference to it with .=: {kw}{names_str} .= {es}"
            ));
        }
        self.error(n, msg);
    }

    pub fn no_rel_ref_temp_read(&mut self, base: NodeId, t: TypeId, member: TypeId) {
        if !self.reachable
            || matches!(
                self.ast.nodes[base].kind,
                NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
            )
        {
            return;
        }
        if !self.has_rel_ref_t(member, false) || self.built_where_received(base, 0) {
            return;
        }
        let ts = self.type_str(t);
        self.error(base, format!("copying a value of type {ts}, which contains self-relative references, is not supported: its links, read out of this copy, would be measured from the copy; read them where the value is stored"));
    }

    /// Where the name written just before position `l` starts (`i64` in
    /// `i64[0]`, `Mode.Off` in `Mode.Off[:]`).
    fn name_start(&self, l: Line) -> Option<Line> {
        if l.line == 0 {
            return None;
        }
        let (_, src) = self.ast.sources.get(l.file_idx)?;
        let text = src.lines().nth(l.line - 1)?;
        let bytes = text.as_bytes();
        let mut i = crate::diag::byte_of_col(text, l.col)?;
        // At the name itself, or at the `[` after it.
        while i > 0
            && matches!(bytes.get(i), Some(b'.') | Some(b'['))
            && !bytes[i - 1].is_ascii_alphanumeric()
        {
            i -= 1;
        }
        while i > 0
            && (bytes[i - 1].is_ascii_alphanumeric()
                || bytes[i - 1] == b'_'
                || bytes[i - 1] == b'.')
        {
            i -= 1;
        }
        Some(Line {
            col: crate::diag::col_of_byte(text, i),
            ..l
        })
    }
}
