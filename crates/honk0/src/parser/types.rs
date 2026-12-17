use crate::ast::*;
use crate::parser::Parser;
use crate::token::{ArrayKind, IntStorage, TType};

impl<'a, 'b> Parser<'a, 'b> {
    pub fn parse_tyargs(&mut self) -> Vec<TypeId> {
        if self.lex.token != TType::Lt {
            return Vec::new();
        }
        self.advance();
        let mut args = Vec::new();
        while self.lex.token != TType::Gt
            && self.lex.token != TType::Shr
            && self.lex.token != TType::Eof
        {
            let pos_before = self.lex.tok_pos;
            args.push(self.parse_type(false));
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
            if self.lex.tok_pos == pos_before {
                break;
            }
        }
        self.expect_closing_angle();
        args
    }

    pub fn parse_length_storage(&mut self, context: &str) -> Option<IntStorage> {
        let s = match self.lex.token {
            TType::TU8 => Some(IntStorage::U8),
            TType::TU16 => Some(IntStorage::U16),
            TType::TU32 => Some(IntStorage::U32),
            TType::TU64 => Some(IntStorage::U64),
            TType::TVarint => Some(IntStorage::Varint),
            _ => {
                self.fail(format!(
                    "unsigned integer storage type or varint expected in {context}, found '{}'",
                    self.tok_str()
                ));
                None
            }
        };
        if s.is_some() {
            self.advance();
        }
        s
    }

    pub fn parse_type(&mut self, varmode: bool) -> TypeId {
        let saved_by = std::mem::replace(&mut self.in_by, false);
        let type_start = self.loc();
        let mut is_const = false;
        let mut is_tracked = false;
        let mut excl = false;
        let mut append = false;
        // `right?` (§14): one of const, append and excl.
        let mut right: Option<String> = None;
        let mut lifetime: Option<String> = None;
        loop {
            if self.lex.token == TType::Lifetime && lifetime.is_none() {
                lifetime = Some(self.lex.attr.clone());
                self.advance();
            } else if self.lex.token == TType::Const && !is_const {
                if let Some(r) = &right {
                    self.fail(format!("a type takes one right, not {r} and const (§14)"));
                }
                right = Some("const".into());
                self.advance();
                is_const = true;
            } else if self.is_contextual("tracked") && !is_tracked {
                self.advance();
                is_tracked = true;
            } else if (self.is_contextual("append") || self.is_contextual("excl"))
                && matches!(
                    self.lex.next,
                    TType::Ident
                        | TType::Const
                        | TType::LParen
                        | TType::ColonColon
                        | TType::Fn
                        | TType::TBool
                        | TType::TVarint
                        | TType::TI8
                        | TType::TI16
                        | TType::TI32
                        | TType::TI64
                        | TType::TU8
                        | TType::TU16
                        | TType::TU32
                        | TType::TU64
                        | TType::TF32
                        | TType::TF64
                )
            {
                // Borrow rights (§9.6): honk0 keeps `excl`, on the first `&`.
                let this = if self.is_contextual("excl") {
                    "excl"
                } else {
                    "append"
                };
                if let Some(r) = &right {
                    self.fail(format!("a type takes one right, not {r} and {this} (§14)"));
                }
                right = Some(this.into());
                excl |= this == "excl";
                append |= this == "append";
                self.advance();
            } else {
                break;
            }
        }

        let mut t = self.parse_type_primary(varmode);
        if is_tracked {
            let mut copy = self.ast.types[t].clone();
            copy.tracked = true;
            t = self.ast.types.len();
            self.ast.types.push(copy);
        }

        let mut constq = is_const;

        loop {
            let line = self.loc();
            match self.lex.token {
                TType::LBracket => {
                    self.advance();
                    if self.lex.token == TType::Colon {
                        self.advance();
                        self.expect_context(TType::RBracket, "slice type");
                        let sl = self.ast.slice_of(t, line);
                        if constq {
                            self.ast.types[sl].cq = true;
                            constq = false;
                        }
                        t = sl;
                        continue;
                    }
                    let akind;
                    let mut size_expr = None;
                    let mut len_storage = None;

                    if self.lex.token == TType::RBracket {
                        self.advance();
                        akind = ArrayKind::Var;
                    } else if self.lex.token == TType::DotDot {
                        self.advance();
                        akind = ArrayKind::Limited;
                        if self.lex.token != TType::RBracket {
                            let saved = self.in_cond;
                            self.in_cond = false;
                            size_expr = Some(self.parse_expr());
                            self.in_cond = saved;
                        }
                        self.expect_context(TType::RBracket, "array type");
                    } else if self.lex.token == TType::Gt {
                        self.advance();
                        self.expect_context(TType::DotDot, "resizable array type");
                        if self.lex.token == TType::Lt {
                            self.advance();
                            akind = ArrayKind::GrowShrink;
                        } else {
                            akind = ArrayKind::Grow;
                        }
                        self.expect_context(TType::RBracket, "array type");
                    } else if self.lex.token.is_prim_type() {
                        akind = ArrayKind::Var;
                        len_storage = self.parse_length_storage("array length type");
                        self.expect_context(TType::RBracket, "array type");
                    } else {
                        akind = ArrayKind::Fixed;
                        let saved = self.in_cond;
                        self.in_cond = false;
                        size_expr = Some(self.parse_expr());
                        self.in_cond = saved;
                        self.expect_context(TType::RBracket, "array type");
                    }

                    let a = self.ast.new_type(
                        TypeKind::Array {
                            akind,
                            sub: t,
                            size_expr,
                            len_storage,
                            size: -1,
                        },
                        line,
                    );
                    t = a;
                    continue;
                }
                TType::BitAnd => {
                    self.advance();
                    let r = self.ast.ref_to(t, line, false);
                    self.ast.types[r].excl = std::mem::take(&mut excl);
                    if std::mem::take(&mut append) {
                        self.ast.surface.append_refs.insert(r);
                    }
                    if constq {
                        self.ast.types[r].cq = true;
                        constq = false;
                    }
                    if self.lex.token == TType::Lt {
                        self.advance();
                        let len_storage = self.parse_length_storage("relative reference width");
                        let mut pool_name = String::new();
                        let mut pool_ns = String::new();
                        let mut pool_at = None;
                        if self.lex.token == TType::In {
                            self.advance();
                            pool_at = Some(self.loc());
                            let (ns, name) = self.parse_storage_name("relative reference pool");
                            pool_name = name;
                            pool_ns = ns;
                        }
                        self.expect_closing_angle();
                        self.ast.types[r].kind = TypeKind::Ref {
                            sub: t,
                            optional: false,
                            len_storage,
                            pool_name,
                            pool_ns,
                            pool: None,
                        };
                        if let Some(l) = pool_at {
                            self.ast.surface.pool_at.insert(r, l);
                        }
                    }
                    t = r;
                    continue;
                }
                TType::Question => {
                    let q_loc = self.loc();
                    self.advance();
                    let is_ref_opt = match &mut self.ast.types[t].kind {
                        TypeKind::Ref { optional, .. } => {
                            let was_opt = *optional;
                            *optional = true;
                            Some(was_opt)
                        }
                        _ => None,
                    };
                    if let Some(was_opt) = is_ref_opt {
                        if was_opt {
                            self.fail_at(q_loc, "type is already optional");
                        }
                    } else {
                        let o = self.ast.ref_to(t, line, true);
                        // `append T?` is an optional reference declared append.
                        if std::mem::take(&mut append) {
                            self.ast.surface.append_refs.insert(o);
                        }
                        if constq {
                            self.ast.types[o].cq = true;
                            constq = false;
                        }
                        t = o;
                    }
                    continue;
                }
                TType::DotDot => {
                    self.advance();
                    let vm_status = match &mut self.ast.types[t].kind {
                        TypeKind::Unresolved { varmode: vm, .. }
                        | TypeKind::Generic { varmode: vm, .. } => {
                            let was_vm = *vm;
                            *vm = true;
                            Some(was_vm)
                        }
                        _ => None,
                    };
                    // At the type as written: where it starts (a primitive
                    // has no position of its own, and a slice's is its `[`).
                    let at = type_start;
                    match vm_status {
                        Some(true) => self.fail_at(at, "type is already variable-mode"),
                        Some(false) => {}
                        None => {
                            self.fail_at(at, "variable mode (..) applies only to ADT type names")
                        }
                    }
                    continue;
                }
                TType::Dot => {
                    self.advance();
                    // A variant type is at its variant's name.
                    let at = self.loc();
                    let name = self.expect_ident_context("variant type");
                    t = self.ast.variant_of(t, name, at);
                    continue;
                }
                _ => break,
            }
        }

        if constq {
            t = self.ast.const_of(t);
        }

        if self.is_contextual("where") {
            let w_line = self.loc();
            self.advance();
            let saved_cond = self.in_cond;
            self.in_cond = true;
            let pred = self.parse_expr();
            self.in_cond = saved_cond;
            t = self
                .ast
                .new_type(TypeKind::Refined { base: t, pred }, w_line);
        }

        if let Some(lt) = lifetime {
            self.ast.surface.type_lifetime.insert(t, lt);
        }

        self.in_by = saved_by;
        t
    }

    pub fn finish_binary_node(
        &mut self,
        op: TType,
        is_disjoint: bool,
        l: NodeId,
        r: NodeId,
        line: crate::diag::Line,
    ) -> NodeId {
        if let (NodeKind::Ident { name: la, .. }, NodeKind::Ident { name: rb, .. }) = (
            self.ast.nodes[l].kind.clone(),
            self.ast.nodes[r].kind.clone(),
        ) && la.starts_with('\'')
            && rb.starts_with('\'')
        {
            let pushed = self.pending_lifetime_rels.len();
            let holds = self.eval_lifetime_rel(op, is_disjoint, &la, &rb);
            let id = self.ast.new_node(NodeKind::BoolLit(holds), line);
            if self.pending_lifetime_rels.len() > pushed {
                self.lifetime_rel_nodes.push(id);
            }
            return self.ast.finish(id, self.prev_loc());
        }
        let id = self
            .ast
            .new_node(NodeKind::Binary { op, lhs: l, rhs: r }, line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn eval_lifetime_rel(&mut self, op: TType, is_disjoint: bool, la: &str, rb: &str) -> bool {
        if self.in_requires_contract {
            self.pending_lifetime_rels
                .push((op, is_disjoint, la.to_string(), rb.to_string()));
            return true;
        }
        let edges = self.lifetime_outlives_edges();
        let outlives = |x: &str, y: &str| x == y || edges.iter().any(|(a, b, _)| a == x && b == y);
        let strict_outlives = |x: &str, y: &str| {
            edges
                .iter()
                .any(|(a, b, strict)| a == x && b == y && *strict)
        };
        let disjoint = |x: &str, y: &str| {
            let from_rel = self.pending_lifetime_rels.iter().any(|(ro, dj, a, b)| {
                let pair = (a == x && b == y) || (a == y && b == x);
                pair && (*dj || matches!(ro, TType::Neq | TType::Gt | TType::Lt))
            });
            let from_excl = x != y
                && self.cur_param_lifetimes.iter().any(|(l, _)| l == x)
                && self.cur_param_lifetimes.iter().any(|(l, _)| l == y)
                && self
                    .cur_param_lifetimes
                    .iter()
                    .any(|(l, ex)| *ex && (l == x || l == y));
            from_rel || from_excl
        };
        if is_disjoint {
            disjoint(la, rb)
        } else {
            match op {
                TType::Eq => outlives(la, rb) && outlives(rb, la),
                TType::Neq => disjoint(la, rb),
                TType::GtEq => outlives(la, rb),
                TType::LtEq => outlives(rb, la),
                TType::Gt => strict_outlives(la, rb),
                TType::Lt => strict_outlives(rb, la),
                _ => false,
            }
        }
    }

    /// A `requires` clause states a lifetime bound only by the relations it
    /// is a conjunction of (§9.7): `'a >= 'b || 'b >= 'a` states neither.
    pub fn keep_conjunct_lifetime_rels(&mut self, expr: NodeId, mark: usize, nodes_mark: usize) {
        fn conjuncts(ast: &Ast, n: NodeId, out: &mut Vec<NodeId>) {
            match ast.nodes[n].kind {
                NodeKind::Binary {
                    op: TType::AndAnd,
                    lhs,
                    rhs,
                } => {
                    conjuncts(ast, lhs, out);
                    conjuncts(ast, rhs, out);
                }
                _ => out.push(n),
            }
        }
        let mut top = Vec::new();
        conjuncts(self.ast, expr, &mut top);
        let rels = self.pending_lifetime_rels.split_off(mark);
        let nodes = self.lifetime_rel_nodes.split_off(nodes_mark);
        for (rel, n) in rels.into_iter().zip(nodes) {
            if top.contains(&n) {
                self.pending_lifetime_rels.push(rel);
            }
        }
    }

    pub fn lifetime_outlives_edges(&self) -> Vec<(String, String, bool)> {
        let mut edges = Vec::new();
        for (op, is_disjoint, a, b) in &self.pending_lifetime_rels {
            if *is_disjoint {
                continue;
            }
            match op {
                TType::Eq => {
                    edges.push((a.clone(), b.clone(), false));
                    edges.push((b.clone(), a.clone(), false));
                }
                TType::GtEq => edges.push((a.clone(), b.clone(), false)),
                TType::Gt => edges.push((a.clone(), b.clone(), true)),
                TType::LtEq => edges.push((b.clone(), a.clone(), false)),
                TType::Lt => edges.push((b.clone(), a.clone(), true)),
                _ => {}
            }
        }
        loop {
            let mut added = false;
            let snap = edges.clone();
            for (a, b, s1) in &snap {
                for (c, d, s2) in &snap {
                    if b == c {
                        let s = *s1 || *s2;
                        if !edges
                            .iter()
                            .any(|(x, y, st)| x == a && y == d && (*st || !s))
                        {
                            edges.push((a.clone(), d.clone(), s));
                            added = true;
                        }
                    }
                }
            }
            if !added {
                break;
            }
        }
        edges
    }

    pub fn record_fn_lifetimes(&mut self, fn_id: FnId) {
        for (lt, _) in &self.cur_param_lifetimes {
            self.ast
                .surface
                .fn_lifetime_outlives
                .insert((fn_id, lt.clone(), lt.clone()));
        }
        for (a, b, _) in self.lifetime_outlives_edges() {
            self.ast.surface.fn_lifetime_outlives.insert((fn_id, a, b));
        }
    }

    pub fn parse_type_primary(&mut self, varmode: bool) -> TypeId {
        let line = self.loc();

        if self.lex.token.is_prim_type() {
            let tok = self.lex.token;
            let t = self.ast.prim_type_for_token(tok, line);
            self.advance();
            let upto = self.is_contextual("upto");
            if let TypeKind::PrimInt(storage) = self.ast.types[t].kind
                && !varmode
                && (self.lex.token == TType::In || upto)
            {
                if !storage.is_index_capable() {
                    self.fail_at(
                        line,
                        format!(
                            "an index type is u8, u16, u32, u64 or i64, not {}",
                            storage.name()
                        ),
                    );
                }
                self.advance();
                let at = self.loc();
                let (ns, name) =
                    self.parse_storage_name(if upto { "bound type" } else { "index type" });
                let qname = Ast::qualified_name(&ns, &name);
                let it = self.ast.new_type(TypeKind::PrimInt(storage), line);
                self.ast.types[it].ix = Some(TypeIndex {
                    name,
                    ns,
                    arr: None,
                    upto,
                    at,
                });
                if matches!(
                    self.lex.token,
                    TType::LBracket | TType::BitAnd | TType::Question | TType::DotDot | TType::Dot
                ) {
                    self.fail(format!(
                        "an index type takes no postfix: parenthesize it, as in ({}{}{}){}",
                        storage.name(),
                        if upto { " upto " } else { " in " },
                        qname,
                        self.lex.token.name()
                    ));
                }
                return it;
            }
            return t;
        }

        match self.lex.token {
            TType::LParen if self.lex.next == TType::RParen => {
                self.advance();
                self.advance();
                self.unit_type(line)
            }
            TType::Ident | TType::ColonColon => {
                let (ns, name) = self.parse_qualified_name();
                let mut args = Vec::new();
                if self.lex.token == TType::Lt {
                    self.advance();
                    loop {
                        args.push(self.parse_type(false));
                        if self.lex.token != TType::Comma {
                            break;
                        }
                        self.advance();
                        if self.lex.token == TType::Gt || self.lex.token == TType::Shr {
                            break;
                        }
                    }
                    self.expect_closing_angle();
                }
                let kind = if self.is_generic(&name) {
                    TypeKind::Generic {
                        name,
                        ns,
                        args,
                        varmode,
                        expansion_binding: 0,
                        expansion_error: String::new(),
                    }
                } else {
                    TypeKind::Unresolved {
                        name,
                        ns,
                        args,
                        varmode,
                        expansion_binding: 0,
                        expansion_error: String::new(),
                    }
                };
                self.ast.new_type(kind, line)
            }
            TType::Fn => {
                self.advance();
                let mut has_sig = false;
                let mut args = Vec::new();
                let mut rets = Vec::new();
                if self.lex.token == TType::LParen {
                    self.advance();
                    has_sig = true;
                    while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                        args.push(self.parse_type(false));
                        if self.lex.token != TType::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect_context(TType::RParen, "function type");
                    if self.lex.token == TType::Arrow {
                        self.advance();
                        if self.lex.token == TType::LParen {
                            self.advance();
                            while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                                rets.push(self.parse_type(false));
                                if self.lex.token != TType::Comma {
                                    break;
                                }
                                self.advance();
                            }
                            self.expect_context(TType::RParen, "function type return list");
                        } else {
                            rets.push(self.parse_type(false));
                        }
                    }
                }
                let mut effects = Vec::new();
                if self.lex.token == TType::Div {
                    effects = self.parse_effect_row();
                }
                let tid = self.ast.new_type(
                    TypeKind::Fn {
                        has_sig,
                        args,
                        rets,
                    },
                    line,
                );
                self.ast.types[tid].effects = effects;
                tid
            }
            TType::LParen => {
                self.advance();
                let t = self.parse_type(false);
                self.expect_context(TType::RParen, "parenthesized type");
                t
            }
            TType::LCurly => {
                self.advance();
                let _binder = self.expect_ident();
                self.expect(TType::Colon);
                let base = self.parse_type(false);
                if self.is_contextual("where") {
                    self.advance();
                } else {
                    self.fail("expected 'where' in refined type");
                }
                let saved_cond = self.in_cond;
                self.in_cond = true;
                let pred = self.parse_expr();
                self.in_cond = saved_cond;
                self.expect(TType::RCurly);
                self.ast.new_type(TypeKind::Refined { base, pred }, line)
            }
            _ => {
                self.fail(format!("type expected, found '{}'", self.tok_str()));
                self.ast.new_type(
                    TypeKind::Unresolved {
                        name: "<error>".to_string(),
                        ns: String::new(),
                        args: Vec::new(),
                        varmode: false,
                        expansion_binding: 0,
                        expansion_error: String::new(),
                    },
                    line,
                )
            }
        }
    }
}
