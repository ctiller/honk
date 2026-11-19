use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::parser::recover::excl_lend_starts;
use crate::token::TType;

fn bin_prec(t: TType) -> i32 {
    match t {
        TType::Mul | TType::Div | TType::Mod => 10,
        TType::Plus | TType::Minus => 9,
        TType::Shl | TType::Shr => 8,
        TType::BitAnd => 7,
        TType::Xor => 6,
        TType::BitOr => 5,
        TType::Lt | TType::Gt | TType::LtEq | TType::GtEq => 4,
        TType::Eq | TType::Neq | TType::DotEq | TType::DotNeq => 3,
        TType::AndAnd => 2,
        TType::OrOr => 1,
        _ => 0,
    }
}

impl<'a, 'b> Parser<'a, 'b> {
    fn at_return_from(&self) -> bool {
        self.is_contextual("from")
            && (self.lex.next == TType::Ident || self.lex.next == TType::ColonColon)
    }

    fn parse_exit_ahead(&self) -> bool {
        self.is_contextual("resume") || self.is_contextual("unwind") || self.is_contextual("become")
    }

    pub fn parse_expr_no_struct_lit(&mut self) -> NodeId {
        let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.in_cond, self.stmt_level, self.stmt_ended) = (true, false, false);
        let e = self.parse_expr();
        (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
        e
    }

    pub fn parse_expr(&mut self) -> NodeId {
        let line = self.loc();
        match self.lex.token {
            TType::If => {
                let e = self.parse_if();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                e
            }
            TType::Match => {
                let e = self.parse_match();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                e
            }
            TType::Block => {
                self.advance();
                let b = self.parse_block_expr();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                let id = self.ast.new_node(NodeKind::EarlyBlock(b), line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::LCurly => {
                let mut b = self.parse_block_expr();
                if self.is_contextual("by") && self.lex.next == TType::LCurly {
                    let by_line = self.loc();
                    self.advance();
                    let by_block = self.parse_block_expr();
                    b = self
                        .ast
                        .new_node(NodeKind::ProofBy { expr: b, by_block }, by_line);
                    b = self.ast.finish(b, self.prev_loc());
                }
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                b
            }
            TType::While => {
                self.advance();
                let cond = self.parse_expr_no_struct_lit();
                self.loop_body = true;
                let body = self.parse_block_expr();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                let id = self.ast.new_node(NodeKind::While { cond, body }, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Loop => {
                self.advance();
                self.loop_body = true;
                let body = self.parse_block_expr();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                let id = self.ast.new_node(NodeKind::LoopExpr { body }, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::For => {
                let e = self.parse_for();
                if self.stmt_level {
                    self.stmt_ended = true;
                }
                e
            }
            TType::Guard => {
                self.fail("guard is a statement: it guards the rest of the block it is in");
                let id = self.ast.new_node(NodeKind::NullLit, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Defer => {
                self.fail("defer is a statement: it runs its body when the block it is in ends");
                let id = self.ast.new_node(NodeKind::NullLit, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Return => {
                self.advance();
                let saved = (self.stmt_level, self.stmt_ended);
                (self.stmt_level, self.stmt_ended) = (false, false);
                let mut vals = Vec::new();
                if self.lex.token != TType::Semi
                    && self.lex.token != TType::RCurly
                    && !self.at_return_from()
                {
                    loop {
                        vals.push(self.parse_expr());
                        if self.lex.token != TType::Comma {
                            break;
                        }
                        self.advance();
                    }
                }
                let (mut from, mut ns) = (String::new(), String::new());
                if self.at_return_from() {
                    self.advance();
                    let (r_ns, r_name) = self.parse_qualified_name();
                    from = r_name;
                    ns = r_ns;
                }
                (self.stmt_level, self.stmt_ended) = saved;
                let mut r = self.ast.new_node(NodeKind::Return { vals, from, ns }, line);
                r = self.ast.finish(r, self.prev_loc());
                if self.is_contextual("by") && self.lex.next == TType::LCurly {
                    let by_line = self.loc();
                    self.advance();
                    let by_block = self.parse_block_expr();
                    r = self
                        .ast
                        .new_node(NodeKind::ProofBy { expr: r, by_block }, by_line);
                    r = self.ast.finish(r, self.prev_loc());
                }
                r
            }
            TType::Break => {
                self.advance();
                let saved = (self.stmt_level, self.stmt_ended);
                (self.stmt_level, self.stmt_ended) = (false, false);
                let val = if self.lex.token != TType::Semi && self.lex.token != TType::RCurly {
                    Some(self.parse_expr())
                } else {
                    None
                };
                (self.stmt_level, self.stmt_ended) = saved;
                let id = self.ast.new_node(NodeKind::Break(val), line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Continue => {
                self.advance();
                let id = self.ast.new_node(NodeKind::Continue, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Ident if self.parse_exit_ahead() => self.parse_exit(line).unwrap(),
            TType::Ident if self.at_quantifier() => self.parse_quantifier(),
            _ => {
                let mut lhs = self.parse_binary(1);
                if self.is_contextual("by") && self.lex.next == TType::LCurly {
                    let by_line = self.loc();
                    self.advance();
                    let by_block = self.parse_block_expr();
                    lhs = self.ast.new_node(
                        NodeKind::ProofBy {
                            expr: lhs,
                            by_block,
                        },
                        by_line,
                    );
                    lhs = self.ast.finish(lhs, self.prev_loc());
                }
                lhs
            }
        }
    }

    pub fn parse_if(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        if self.lex.token == TType::Let {
            self.advance();
            let p = self.parse_destructure();
            self.expect_context(TType::Assign, "if let");
            let e = self.parse_expr_no_struct_lit();
            let then_b = self.parse_block_expr();
            let else_b = if self.lex.token == TType::Else {
                self.advance();
                if self.lex.token == TType::If {
                    Some(self.parse_if())
                } else {
                    Some(self.parse_block_expr())
                }
            } else {
                None
            };
            return self.if_let(&p, e, then_b, else_b, line);
        }
        let cond = self.parse_expr_no_struct_lit();
        let then_b = self.parse_block_expr();
        let else_b = if self.lex.token == TType::Else {
            self.advance();
            if self.lex.token == TType::If {
                Some(self.parse_if())
            } else {
                Some(self.parse_block_expr())
            }
        } else {
            None
        };
        let id = self.ast.new_node(
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_for(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        let by_ref = if self.lex.token == TType::BitAnd {
            self.advance();
            true
        } else {
            false
        };
        let mut pattern_decls = Vec::new();
        let var = if self.starts_destructure() {
            // `for Point { x, y } in …` (§6.5).
            let p = self.parse_destructure();
            let (t, decls) = self.for_pattern(&p);
            pattern_decls = decls;
            t
        } else {
            self.expect_ident_context("for binding")
        };
        let (mut var_type, mut idx_var, mut idx_type) = (None, String::new(), None);
        let mut idx_at = line;
        if self.lex.token == TType::Colon {
            self.advance();
            var_type = Some(self.parse_type(true));
        }
        if self.lex.token == TType::Comma {
            self.advance();
            idx_at = self.loc();
            idx_var = self.expect_ident_context("for index binding");
            if self.lex.token == TType::Colon {
                self.advance();
                idx_type = Some(self.parse_type(true));
            }
        }
        self.expect_context(TType::In, "for statement");
        let mut iter = self.parse_expr_no_struct_lit();
        if self.lex.token == TType::DotDot {
            self.advance();
            let hi = self.parse_expr_no_struct_lit();
            iter = self
                .ast
                .new_node(NodeKind::RangeExpr { lo: iter, hi }, line);
            self.ast.finish(iter, self.prev_loc());
        }
        self.loop_body = true;
        let body = self.parse_block_expr();
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            stmts.splice(0..0, pattern_decls);
        }
        let id = self.ast.new_node(
            NodeKind::ForLoop {
                by_ref,
                var,
                idx_var,
                idx_at,
                var_type,
                idx_type,
                iter,
                body,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_match(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        let scrutinee = self.parse_expr_no_struct_lit();
        self.expect_context(TType::LCurly, "match expression");
        let mut arms = Vec::new();
        self.parse_arms(&mut arms);
        self.expect_context(TType::RCurly, "match expression");
        if arms.is_empty() {
            self.fail_at(line, "match must have at least one arm");
        }
        let id = self
            .ast
            .new_node(NodeKind::MatchExpr { scrutinee, arms }, line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_arms(&mut self, arms: &mut Vec<MatchArm>) {
        let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.stmt_level, self.stmt_ended) = (false, false);
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            if self.lex.token == TType::Const && self.lex.next == TType::For {
                let cf = self.parse_const_for_mode(false, true, self.loc());
                arms.push(MatchArm {
                    pat: None,
                    body: None,
                    expansion: Some(cf),
                    generated: false,
                    variants: Vec::new(),
                    binder: None,
                    ranges: Vec::new(),
                });
            } else {
                let pat = self.parse_pattern();
                self.expect_context(TType::FatArrow, "match arm");
                let body = self.parse_expr();
                arms.push(MatchArm {
                    pat: Some(pat),
                    body: Some(body),
                    expansion: None,
                    generated: false,
                    variants: Vec::new(),
                    binder: None,
                    ranges: Vec::new(),
                });
            }
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
    }

    pub fn parse_pattern(&mut self) -> Pattern {
        let at = self.loc();
        if self.lex.token == TType::Ident && self.lex.attr == "_" {
            self.advance();
            if self.lex.token == TType::Comma {
                self.fail_at(at, "_ cannot be listed with other patterns");
            }
            return Pattern {
                is_wildcard: true,
                items: Vec::new(),
                by_ref: false,
                binder: String::new(),
                at,
                binder_at: at,
            };
        }
        let mut items = Vec::new();
        loop {
            items.push(self.parse_pattern_item());
            let last = items.last().unwrap();
            let is_lone = match self.ast.nodes[last.lo].kind {
                NodeKind::Ident { ref name, .. } => last.hi.is_none() && !name.contains("::"),
                _ => false,
            };
            if is_lone && (self.lex.token == TType::BitAnd || self.lex.token == TType::Ident) {
                let in_list =
                    "a list of patterns binds no payload: give the variant an arm of its own";
                if items.len() > 1 {
                    self.fail(in_list);
                }
                let binder_at = self.loc();
                let by_ref = if self.lex.token == TType::BitAnd {
                    self.advance();
                    true
                } else {
                    false
                };
                let binder = self.expect_ident_context("match binding");
                if self.lex.token == TType::Comma {
                    self.fail(in_list);
                }
                return Pattern {
                    is_wildcard: false,
                    items,
                    by_ref,
                    binder,
                    at,
                    binder_at,
                };
            }
            if self.lex.token != TType::Comma {
                return Pattern {
                    is_wildcard: false,
                    items,
                    by_ref: false,
                    binder: String::new(),
                    at,
                    binder_at: at,
                };
            }
            self.advance();
            if self.lex.token == TType::Ident && self.lex.attr == "_" {
                self.fail("_ cannot be listed with other patterns");
            }
        }
    }

    fn parse_pattern_item(&mut self) -> PatItem {
        let lo = self.parse_pattern_bound();
        let hi = if self.lex.token == TType::DotDot {
            self.advance();
            Some(self.parse_pattern_bound())
        } else {
            None
        };
        PatItem {
            lo,
            hi,
            variant_owner: None,
        }
    }

    fn parse_pattern_bound(&mut self) -> NodeId {
        let line = self.loc();
        let neg = if self.lex.token == TType::Minus {
            self.advance();
            true
        } else {
            false
        };
        let op_line = self.loc();
        if self.lex.token == TType::Ident || self.lex.token == TType::ColonColon {
            let (ns, name) = self.parse_qualified_name();
            let id = self.ast.new_node(NodeKind::Ident { name, ns }, op_line);
            self.ast.finish(id, self.prev_loc());
            return if neg {
                let u = self.ast.new_node(
                    NodeKind::Unary {
                        op: TType::Minus,
                        expr: id,
                    },
                    line,
                );
                self.ast.finish(u, self.prev_loc())
            } else {
                id
            };
        }
        if self.lex.token != TType::IntLit {
            self.fail(format!(
                "integer constant expected in match pattern, found '{}'",
                self.tok_str()
            ));
        }
        if neg && self.lex.is_uns && self.lex.ival != i64::MIN {
            self.fail("negated literal too large for i64");
        }
        let val = if neg {
            (0u64.wrapping_sub(self.lex.ival as u64)) as i64
        } else {
            self.lex.ival
        };
        let attr = if neg {
            String::new()
        } else {
            self.lex.attr.clone()
        };
        let is_uns = !neg && self.lex.is_uns;
        self.advance();
        let id = self
            .ast
            .new_node(NodeKind::IntLit { val, attr, is_uns }, line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_binary(&mut self, min_prec: i32) -> NodeId {
        let mut l = self.parse_unary();
        loop {
            if self.stmt_ended {
                return l;
            }
            let is_disjoint = self.is_contextual("disjoint");
            let prec = if is_disjoint {
                4
            } else {
                bin_prec(self.lex.token)
            };
            if prec < min_prec || prec == 0 {
                return l;
            }
            let op = if is_disjoint {
                TType::Neq
            } else {
                self.lex.token
            };
            let line = self.loc();
            self.advance();
            let (sl, se) = (self.stmt_level, self.stmt_ended);
            (self.stmt_level, self.stmt_ended) = (false, false);
            let r = self.parse_binary(prec + 1);
            (self.stmt_level, self.stmt_ended) = (sl, se);
            l = self.finish_binary_node(op, is_disjoint, l, r, line);
        }
    }

    pub fn parse_unary(&mut self) -> NodeId {
        let line = self.loc();
        match self.lex.token {
            TType::Minus | TType::Not | TType::BitNot | TType::BitAnd => {
                let op = self.lex.token;
                self.advance();
                let (sl, se) = (self.stmt_level, self.stmt_ended);
                self.stmt_level = false;
                self.stmt_ended = false;
                let expr = self.parse_unary();
                self.stmt_level = sl;
                self.stmt_ended = se;
                let id = self.ast.new_node(NodeKind::Unary { op, expr }, line);
                self.ast.finish(id, self.prev_loc())
            }
            // An `excl` lend (§9.6) is not modeled by honk0: accept and ignore it.
            TType::Ident if self.is_contextual("excl") && excl_lend_starts(self.lex.next) => {
                self.advance();
                let e = self.parse_excl_operand(line);
                self.ast.nodes[e].excl_at = Some(line);
                e
            }
            _ => self.parse_postfix(),
        }
    }

    pub fn parse_postfix(&mut self) -> NodeId {
        let mut e = self.parse_primary();
        loop {
            if self.stmt_ended {
                return e;
            }
            let line = self.loc();
            match self.lex.token {
                TType::LParen => {
                    self.advance();
                    e = self.parse_call_rest(e, Vec::new(), self.ast.nodes[e].line);
                }
                TType::LBracket => {
                    e = self.parse_index_or_slice(e, line);
                }
                TType::Dot => {
                    self.advance();
                    if self.lex.token != TType::Ident {
                        self.fail(format!(
                            "expected identifier in field access, found '{}'",
                            self.tok_str()
                        ));
                        let d = self.ast.new_node(
                            NodeKind::Dot {
                                obj: e,
                                name: String::new(),
                                ns: self.current_ns.clone(),
                                incomplete: true,
                            },
                            line,
                        );
                        return self.ast.finish(d, self.prev_loc());
                    }
                    let name = self.expect_ident_context("field access");
                    if self.lex.token == TType::LCurly
                        && !self.in_cond
                        && let NodeKind::Ident {
                            name: ref base_name,
                            ref ns,
                        } = self.ast.nodes[e].kind
                    {
                        let base_ty = self.ast.new_type(
                            TypeKind::Unresolved {
                                name: base_name.clone(),
                                ns: ns.clone(),
                                args: Vec::new(),
                                varmode: false,
                                expansion_binding: 0,
                                expansion_error: String::new(),
                            },
                            self.ast.nodes[e].line,
                        );
                        let vty = self.ast.variant_of(base_ty, name, line);
                        // A variant literal starts at its enum's name.
                        let start = self.ast.nodes[e].line;
                        e = self.parse_struct_lit_body(vty, start);
                        continue;
                    }
                    let id = self.ast.new_node(
                        NodeKind::Dot {
                            obj: e,
                            name,
                            ns: self.current_ns.clone(),
                            incomplete: false,
                        },
                        line,
                    );
                    e = self.ast.finish(id, self.prev_loc());
                }
                TType::As => {
                    self.advance();
                    let unchecked = if self.lex.token == TType::Not {
                        self.advance();
                        true
                    } else {
                        false
                    };
                    let ty = self.parse_type(false);
                    let id = self.ast.new_node(
                        NodeKind::AsCast {
                            expr: e,
                            ty,
                            unchecked,
                        },
                        line,
                    );
                    e = self.ast.finish(id, self.prev_loc());
                }
                _ => return e,
            }
        }
    }

    pub fn parse_call_rest(&mut self, callee: NodeId, tyargs: Vec<TypeId>, line: Line) -> NodeId {
        let (saved, sl, se) = (self.in_cond, self.stmt_level, self.stmt_ended);
        self.in_cond = false;
        self.stmt_level = false;
        self.stmt_ended = false;
        let mut args = Vec::new();
        while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
            args.push(self.parse_expr());
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        self.expect_context(TType::RParen, "call arguments");
        let fliteral_at = self.splice_fliterals(callee, &mut args);
        if let NodeKind::Dot { name, obj, .. } = &self.ast.nodes[callee].kind
            && name == "format"
            && let [lit] = args.as_slice()
            && self.ast.surface.fliterals.contains(lit)
        {
            let at = self.ast.nodes[*lit].line;
            let start = self.ast.nodes[*obj].line;
            self.ast.surface.format_call_at.insert(at, start);
        }
        self.in_cond = saved;
        self.stmt_level = sl;
        self.stmt_ended = se;
        let trailing = if self.lex.token == TType::LCurly && !self.in_cond {
            let fv = self.parse_fun_val(self.loc(), false);
            if self.stmt_level {
                self.stmt_ended = true;
            }
            Some(fv)
        } else {
            None
        };
        let id = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs,
                args,
                trailing,
            },
            line,
        );
        if let Some(l) = fliteral_at {
            self.ast.surface.fliteral_at.insert(line, l);
        }
        self.ast.finish(id, self.prev_loc())
    }

    /// `print(f"…")` and `format(out, f"…")` take the literal's parts.
    fn splice_fliterals(&mut self, callee: NodeId, args: &mut Vec<NodeId>) -> Option<Line> {
        let NodeKind::Ident { name, ns } = &self.ast.nodes[callee].kind else {
            return None;
        };
        let at = match (name.as_str(), ns.is_empty()) {
            ("print", true) => 0,
            ("format", true) => 1,
            _ => return None,
        };
        if args.len() != at + 1 || !self.ast.surface.fliterals.contains(&args[at]) {
            return None;
        }
        if let NodeKind::Call { args: parts, .. } = &self.ast.nodes[args[at]].kind {
            let parts = parts.clone();
            let start = self.ast.nodes[args[at]].line;
            args.truncate(at);
            args.extend(parts);
            return Some(start);
        }
        None
    }

    pub fn parse_index_or_slice(&mut self, obj: NodeId, line: Line) -> NodeId {
        self.advance();
        let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.in_cond, self.stmt_level, self.stmt_ended) = (false, false, false);
        let mut lo = None;
        let mut lo_from_end = false;
        let mut is_slice = self.lex.token == TType::DotDot;
        let mut caret = None;
        if !is_slice {
            if self.lex.token == TType::Xor {
                caret = Some(self.loc());
                self.advance();
                lo_from_end = true;
            }
            lo = Some(self.parse_expr());
            is_slice = self.lex.token == TType::DotDot;
        }
        let res = if is_slice {
            self.advance();
            let (mut hi, mut hi_from_end) = (None, false);
            if self.lex.token != TType::RBracket {
                if self.lex.token == TType::Xor {
                    self.advance();
                    hi_from_end = true;
                }
                hi = Some(self.parse_expr());
            }
            self.ast.new_node(
                NodeKind::SliceExpr {
                    obj,
                    lo,
                    hi,
                    lo_from_end,
                    hi_from_end,
                },
                line,
            )
        } else {
            if let Some(at) = caret {
                self.fail_at(at, "'^' bounds are only valid in slices");
            }
            self.ast.new_node(
                NodeKind::Index {
                    obj,
                    idx: lo.unwrap(),
                },
                line,
            )
        };
        self.expect_context(TType::RBracket, "indexing");
        (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
        self.ast.finish(res, self.prev_loc())
    }
}
