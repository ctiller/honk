use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::token::TType;

pub(crate) fn is_block_ended(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::IfExpr { .. }
            | NodeKind::MatchExpr { .. }
            | NodeKind::While { .. }
            | NodeKind::ForLoop { .. }
            | NodeKind::LoopExpr { .. }
            | NodeKind::Block { .. }
            | NodeKind::EarlyBlock(_)
            | NodeKind::WithExpr { .. }
            | NodeKind::ProofBy { .. }
            | NodeKind::Call {
                trailing: Some(_),
                ..
            }
            | NodeKind::ConstFor { .. }
    )
}

impl<'a, 'b> Parser<'a, 'b> {
    pub fn parse_block_expr(&mut self) -> NodeId {
        let line = self.loc();
        self.expect_context(TType::LCurly, "block");
        self.parse_block_body(line)
    }

    /// A `by` block, in which a statement beginning with `use` is a
    /// `usestmt` (language §14.1).
    pub fn parse_by_block(&mut self) -> NodeId {
        let saved = std::mem::replace(&mut self.in_by, true);
        let b = self.parse_block_expr();
        self.in_by = saved;
        b
    }

    /// `use e;` in a `by` block (proofs §4.1, language §14.1), kept as a
    /// call of `use` with the witness as its one argument.
    fn parse_use_stmt(&mut self) -> NodeId {
        let line = self.loc();
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: self.lex.attr.clone(),
                ns: String::new(),
            },
            line,
        );
        self.advance();
        let e = self.parse_expr();
        self.expect_context(TType::Semi, "use statement");
        let id = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args: vec![e],
                trailing: None,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_block_body(&mut self, line: Line) -> NodeId {
        let (saved_in_cond, saved_sl, saved_se) = (self.in_cond, self.stmt_level, self.stmt_ended);
        self.in_cond = false;
        let mut stmts = Vec::new();
        let mut tail = None;
        let broken_at = -1;
        self.block_depth += 1;
        // Loop contracts come first in a loop body (language §6.4).
        let mut leading = std::mem::take(&mut self.loop_body);

        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            self.stmt_level = false;
            self.stmt_ended = false;
            leading = leading && self.starts_loop_contract();
            self.contract_ok = leading;
            let pos_before = self.lex.tok_pos;
            if self.lex.token == TType::Guard {
                let g = self.parse_guard();
                // The rest of the block: an `if`'s then branch, or, for a
                // `guard let`, the tail of its match arm or block.
                let rest = match &self.ast.nodes[g].kind {
                    NodeKind::IfExpr { then_b, .. } => Some(*then_b),
                    NodeKind::MatchExpr { arms, .. } => {
                        arms.first().and_then(|a| a.body).and_then(|b| {
                            match self.ast.nodes[b].kind {
                                NodeKind::Block { tail, .. } => tail,
                                _ => None,
                            }
                        })
                    }
                    NodeKind::Block { tail, .. } => *tail,
                    _ => None,
                };
                let rest_has_tail = rest.is_some_and(|r| {
                    matches!(
                        self.ast.nodes[r].kind,
                        NodeKind::Block { tail: Some(_), .. }
                    )
                });
                if rest_has_tail {
                    tail = Some(g);
                } else {
                    stmts.push(g);
                }
                self.block_depth -= 1;
                (self.in_cond, self.stmt_level, self.stmt_ended) =
                    (saved_in_cond, saved_sl, saved_se);
                let id = self.ast.new_node(
                    NodeKind::Block {
                        stmts,
                        tail,
                        broken_at,
                    },
                    line,
                );
                return self.ast.finish(id, self.prev_loc());
            }

            if self.in_by && self.is_contextual("use") {
                let u = self.parse_use_stmt();
                stmts.push(u);
                continue;
            }
            let is_decl_or_control = match self.lex.token {
                TType::Let
                | TType::Var
                | TType::Struct
                | TType::Enum
                | TType::Type
                | TType::Fn
                | TType::Extern
                | TType::Export
                | TType::Defer => true,
                TType::Const => self.lex.next == TType::For,
                _ => {
                    (self.is_contextual("tracked")
                        && matches!(self.lex.next, TType::Struct | TType::Enum))
                        || (self.is_contextual("spec")
                            && matches!(self.lex.next, TType::Fn | TType::Extern | TType::Export))
                        || (self.is_contextual("proof")
                            && matches!(
                                self.lex.next,
                                TType::Ident | TType::LParen | TType::ColonColon | TType::Fn
                            ))
                        || (self.is_contextual("effect") && self.lex.next == TType::Ident)
                        || (self.is_contextual("handler") && self.lex.next == TType::Ident)
                        || (self.is_contextual("verified")
                            && matches!(self.lex.next, TType::LParen | TType::Fn))
                        || self.starts_loop_contract()
                        || self.is_contextual("assert")
                        || (self.is_contextual("calc") && self.lex.next == TType::LCurly)
                        || ((self.is_contextual("reveal") || self.is_contextual("hide"))
                            && self.lex.next == TType::Ident)
                }
            };

            if is_decl_or_control {
                if let Some(s) = self.parse_statement() {
                    stmts.push(s);
                }
                stmts.append(&mut self.extra_stmts);
                if self.lex.tok_pos == pos_before
                    && self.lex.token != TType::RCurly
                    && self.lex.token != TType::Eof
                {
                    self.advance();
                }
                continue;
            }

            self.stmt_level = true;
            self.stmt_ended = false;
            let e = self.parse_expr();
            self.stmt_level = false;
            let s_line = self.loc();
            if !self.stmt_ended {
                self.check_target(e);
                match self.lex.token {
                    TType::Assign
                    | TType::DotAssign
                    | TType::PlusEq
                    | TType::MinusEq
                    | TType::MulEq
                    | TType::DivEq
                    | TType::ModEq
                    | TType::AndEq
                    | TType::OrEq
                    | TType::XorEq
                    | TType::ShlEq
                    | TType::ShrEq => {
                        let op = self.lex.token;
                        self.advance();
                        let rhs = self.parse_expr();
                        self.expect_context(TType::Semi, "assignment statement");
                        // `[a, b] = …`, `Point { x, y } = …` (language §4.4).
                        if op == TType::Assign
                            && let Some(p) = self.expr_pattern(e)
                        {
                            let line = self.ast.nodes[e].line;
                            let b = self.destructure_assign(&p, rhs, line);
                            stmts.push(b);
                            continue;
                        }
                        let id = self
                            .ast
                            .new_node(NodeKind::Assign { op, lhs: e, rhs }, s_line);
                        stmts.push(self.ast.finish(id, self.prev_loc()));
                        continue;
                    }
                    TType::Inc | TType::Dec => {
                        let op = self.lex.token;
                        self.advance();
                        self.expect_context(TType::Semi, "increment statement");
                        let id = self.ast.new_node(NodeKind::IncDec { op, lhs: e }, s_line);
                        stmts.push(self.ast.finish(id, self.prev_loc()));
                        continue;
                    }
                    TType::Comma => {
                        let ma = self.parse_multi_assign_with_first(e, s_line);
                        stmts.push(ma);
                        continue;
                    }
                    _ => {}
                }
            }
            if self.lex.token == TType::Semi {
                self.advance();
                stmts.push(e);
                continue;
            }
            if self.lex.token == TType::RCurly {
                tail = Some(e);
                break;
            }
            if is_block_ended(&self.ast.nodes[e].kind) {
                stmts.push(e);
                continue;
            }
            self.fail(format!(
                "';' expected after expression, found '{}'",
                self.tok_str()
            ));
            stmts.push(e);
            self.resync();
            if self.lex.tok_pos == pos_before
                && self.lex.token != TType::RCurly
                && self.lex.token != TType::Eof
            {
                self.advance();
            }
        }

        self.expect_context(TType::RCurly, "block");
        self.block_depth -= 1;
        (self.in_cond, self.stmt_level, self.stmt_ended) = (saved_in_cond, saved_sl, saved_se);
        self.check_block_names(&stmts);
        let id = self.ast.new_node(
            NodeKind::Block {
                stmts,
                tail,
                broken_at,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    /// Two of a block's `fn`, `struct`, `enum` and `type` declarations of
    /// one name are an error unless both are functions (language §11.1).
    fn check_block_names(&mut self, stmts: &[NodeId]) {
        let mut seen: Vec<(String, bool)> = Vec::new();
        for &s in stmts {
            let (name, at, is_fn) = match self.ast.nodes[s].kind {
                NodeKind::FnDecl(f) => {
                    let f = &self.ast.functions[f];
                    (f.name.clone(), f.name_at, true)
                }
                NodeKind::StructDecl(t) => {
                    let t = &self.ast.structs[t];
                    (t.name.clone(), t.name_at, false)
                }
                NodeKind::EnumDecl(t) => (
                    self.ast.enums[t].name.clone(),
                    self.ast.nodes[s].line,
                    false,
                ),
                NodeKind::AliasDecl(t) => (
                    self.ast.aliases[t].name.clone(),
                    self.ast.nodes[s].line,
                    false,
                ),
                _ => continue,
            };
            if let Some(&(_, f)) = seen.iter().find(|(n, _)| *n == name)
                && !(f && is_fn)
            {
                self.fail_at(at, format!("name already declared in this block: {name}"));
            }
            seen.push((name, is_fn));
        }
    }

    /// Whether the token starts an `invariant` or `decreases` statement.
    fn starts_loop_contract(&self) -> bool {
        (self.is_contextual("invariant") || self.is_contextual("decreases"))
            && !matches!(self.lex.next, TType::Assign | TType::Colon | TType::LParen)
    }

    pub fn parse_statement(&mut self) -> Option<NodeId> {
        let line = self.loc();
        let is_inv = self.is_contextual("invariant");
        let contract_ok = std::mem::take(&mut self.contract_ok);
        if self.starts_loop_contract() {
            if !contract_ok {
                let what = if is_inv { "invariant" } else { "decreases" };
                self.fail_at(
                    line,
                    format!("{what} must come first in a loop body (§6.4)"),
                );
            }
            self.advance();
            let kind = if is_inv {
                ContractKind::Invariant
            } else {
                ContractKind::Decreases
            };
            let expr = self.parse_expr();
            self.expect(TType::Semi);
            let id = self
                .ast
                .new_node(NodeKind::ContractStmt(Contract { kind, expr, line }), line);
            return Some(self.ast.finish(id, self.prev_loc()));
        }

        // A statement beginning with `assert` is always the statement
        // (language §14.1); no function is named `assert`.
        if self.is_contextual("assert") {
            self.advance();
            let saved = (self.stmt_level, self.stmt_ended);
            (self.stmt_level, self.stmt_ended) = (false, false);
            let mut expr = self.parse_expr();
            (self.stmt_level, self.stmt_ended) = saved;
            let mut by_block = None;
            if let NodeKind::ProofBy {
                expr: inner,
                by_block: b,
            } = self.ast.nodes[expr].kind
            {
                expr = inner;
                by_block = Some(b);
            } else if self.is_contextual("by") && self.lex.next == TType::LCurly {
                self.advance();
                by_block = Some(self.parse_by_block());
            }
            self.expect(TType::Semi);
            let id = self
                .ast
                .new_node(NodeKind::AssertStmt { expr, by_block }, line);
            return Some(self.ast.finish(id, self.prev_loc()));
        }

        if self.is_contextual("calc") && self.lex.next == TType::LCurly {
            self.advance();
            self.expect(TType::LCurly);
            let mut steps = Vec::new();
            while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
                let step_line = self.loc();
                let (lhs, op, rhs, by_block) = match self.lex.token {
                    TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt => {
                        let op = self.lex.token;
                        self.advance();
                        let rhs_e = self.parse_expr();
                        let (rhs, bb) = if let NodeKind::ProofBy { expr, by_block } =
                            self.ast.nodes[rhs_e].kind
                        {
                            (expr, Some(by_block))
                        } else if self.is_contextual("by") && self.lex.next == TType::LCurly {
                            self.advance();
                            (rhs_e, Some(self.parse_by_block()))
                        } else {
                            (rhs_e, None)
                        };
                        (None, op, rhs, bb)
                    }
                    _ => {
                        let e = self.parse_expr();
                        let mut bb = None;
                        let unpacked =
                            if let NodeKind::ProofBy { expr, by_block } = self.ast.nodes[e].kind {
                                bb = Some(by_block);
                                expr
                            } else if self.is_contextual("by") && self.lex.next == TType::LCurly {
                                self.advance();
                                bb = Some(self.parse_by_block());
                                e
                            } else {
                                e
                            };
                        if let NodeKind::Binary { op, lhs, rhs } = self.ast.nodes[unpacked].kind {
                            if matches!(
                                op,
                                TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt
                            ) {
                                (Some(lhs), op, rhs, bb)
                            } else {
                                self.fail(
                                    "comparison operator (==, <=, <, >=, >) expected in calc step",
                                );
                                (Some(lhs), TType::Eq, rhs, bb)
                            }
                        } else {
                            self.fail(
                                "comparison operator (==, <=, <, >=, >) expected in calc step",
                            );
                            (None, TType::Eq, unpacked, bb)
                        }
                    }
                };
                if self.lex.token == TType::Semi {
                    self.advance();
                }
                steps.push(CalcStep {
                    op,
                    lhs,
                    rhs,
                    by_block,
                    line: step_line,
                });
            }
            self.expect(TType::RCurly);
            if self.lex.token == TType::Semi {
                self.advance();
            }
            let id = self.ast.new_node(NodeKind::CalcStmt(steps), line);
            return Some(self.ast.finish(id, self.prev_loc()));
        }

        let is_rev = self.is_contextual("reveal");
        let is_hide = self.is_contextual("hide");
        if (is_rev || is_hide) && self.lex.next == TType::Ident {
            self.advance();
            let (ns, name) = self.parse_qualified_name();
            let (leaf, q_ns, _) = crate::ast::split_name(&name, &ns);
            let full_name = Ast::qualified_name(q_ns, leaf);
            self.expect(TType::Semi);
            let id = self.ast.new_node(
                NodeKind::RevealStmt {
                    is_hide,
                    name: full_name,
                },
                line,
            );
            return Some(self.ast.finish(id, self.prev_loc()));
        }

        if self.lex.token == TType::Const && self.lex.next == TType::For {
            return Some(self.parse_const_for(line));
        }

        if matches!(self.lex.token, TType::Let | TType::Var) {
            let vd = self.parse_var_decl(false, false);
            self.expect_context(TType::Semi, "variable declaration");
            return Some(vd);
        }

        if matches!(
            self.lex.token,
            TType::Struct | TType::Enum | TType::Type | TType::Fn | TType::Extern | TType::Export
        ) || (self.is_contextual("tracked")
            && matches!(self.lex.next, TType::Struct | TType::Enum))
            || (self.is_contextual("spec")
                && matches!(self.lex.next, TType::Fn | TType::Extern | TType::Export))
            || (self.is_contextual("proof")
                && matches!(
                    self.lex.next,
                    TType::Ident | TType::LParen | TType::ColonColon | TType::Fn
                ))
            || (self.is_contextual("effect") && self.lex.next == TType::Ident)
            || (self.is_contextual("handler") && self.lex.next == TType::Ident)
            || (self.is_contextual("verified")
                && matches!(self.lex.next, TType::LParen | TType::Fn))
        {
            return self.parse_top_decl(true);
        }

        // parse_block_body calls this only where is_decl_or_control holds
        // (guards and expression statements it parses itself), and `defer`
        // is the one such token left.
        Some(self.parse_defer())
    }

    pub fn parse_defer(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        let body = if self.lex.token == TType::LCurly {
            let b = self.parse_block_expr();
            if self.lex.token == TType::Semi {
                self.advance();
            }
            b
        } else {
            match self.lex.token {
                TType::Let
                | TType::Var
                | TType::Const
                | TType::Guard
                | TType::Defer
                | TType::Fn
                | TType::Extern
                | TType::Export => {
                    self.fail(format!(
                        "defer takes a statement or a block, not `{}`",
                        self.tok_str()
                    ));
                }
                _ => {}
            }
            let stmt = self.parse_expr_statement();
            let b = self.ast.new_node(
                NodeKind::Block {
                    stmts: vec![stmt],
                    tail: None,
                    broken_at: -1,
                },
                line,
            );
            self.ast.finish(b, self.prev_loc())
        };
        let id = self.ast.new_node(NodeKind::Defer(body), line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_multi_assign_with_first(&mut self, first: NodeId, line: Line) -> NodeId {
        let mut targets = vec![first];
        while self.lex.token == TType::Comma {
            self.advance();
            let t = self.parse_expr();
            self.reject_paren_target(t);
            targets.push(t);
        }
        match self.lex.token {
            TType::DotAssign
            | TType::PlusEq
            | TType::MinusEq
            | TType::MulEq
            | TType::DivEq
            | TType::ModEq
            | TType::AndEq
            | TType::OrEq
            | TType::XorEq
            | TType::ShlEq
            | TType::ShrEq => {
                self.fail(format!(
                    "several targets take a call's results with `=` alone, not `{}` (§7.1)",
                    self.tok_str()
                ));
            }
            _ => {}
        }
        if self.lex.token != TType::Assign {
            let first_line = self.ast.nodes[first].line;
            self.fail_at(
                first_line,
                "several values exist only in `return a, b;` and in a call's results, \
                 so a block or branch cannot end in `a, b`: return from each branch instead (§7.1)",
            );
        } else {
            self.advance();
        }
        let rhs = self.parse_expr();
        self.expect_context(TType::Semi, "assignment statement");
        let mut names = Vec::new();
        for i in 0..targets.len() {
            names.push(format!("result#{}", i + 1));
        }
        let vd = self.ast.new_node(
            NodeKind::VarDecl {
                is_var: false,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: true,
                names: names.clone(),
                ns: self.current_ns.clone(),
                ty: None,
                inits: vec![rhs],
                doc: String::new(),
            },
            line,
        );
        self.ast.finish(vd, self.prev_loc());
        let mut stmts = vec![vd];
        for (i, target) in targets.into_iter().enumerate() {
            let ident = self.ast.new_node(
                NodeKind::Ident {
                    name: names[i].clone(),
                    ns: self.current_ns.clone(),
                },
                line,
            );
            self.ast.finish(ident, self.prev_loc());
            let assign = self.ast.new_node(
                NodeKind::Assign {
                    op: TType::Assign,
                    lhs: target,
                    rhs: ident,
                },
                line,
            );
            self.ast.finish(assign, self.prev_loc());
            stmts.push(assign);
        }
        let b = self.ast.new_node(
            NodeKind::Block {
                stmts,
                tail: None,
                broken_at: -1,
            },
            line,
        );
        self.ast.finish(b, self.prev_loc())
    }

    pub fn parse_guard(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        if self.lex.token == TType::Let {
            self.advance();
            let p = self.parse_destructure();
            self.expect_context(TType::Assign, "guard let");
            let e = self.parse_expr_no_struct_lit();
            let else_b = if self.lex.token == TType::Else {
                self.advance();
                let eb = self.parse_block_expr();
                if self.lex.token == TType::Semi {
                    self.advance();
                }
                Some(eb)
            } else {
                self.expect_context(TType::Semi, "guard");
                None
            };
            let rest = self.parse_block_body(line);
            return self.if_let(&p, e, rest, else_b, line);
        }
        let cond = self.parse_expr_no_struct_lit();
        let else_b = if self.lex.token == TType::Else {
            self.advance();
            let eb = self.parse_block_expr();
            if self.lex.token == TType::Semi {
                self.advance();
            }
            Some(eb)
        } else {
            self.expect_context(TType::Semi, "guard");
            None
        };
        let rest = self.parse_block_body(line);
        let id = self.ast.new_node(
            NodeKind::IfExpr {
                cond,
                then_b: rest,
                else_b,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    fn reject_paren_target(&mut self, _e: NodeId) {}

    /// Rejects `e` as a parenthesized target when an assignment follows.
    fn check_target(&mut self, e: NodeId) {
        if matches!(
            self.lex.token,
            TType::Assign
                | TType::DotAssign
                | TType::PlusEq
                | TType::MinusEq
                | TType::MulEq
                | TType::DivEq
                | TType::ModEq
                | TType::AndEq
                | TType::OrEq
                | TType::XorEq
                | TType::ShlEq
                | TType::ShrEq
                | TType::Inc
                | TType::Dec
                | TType::Comma
        ) {
            self.reject_paren_target(e);
        }
    }

    pub fn parse_expr_statement(&mut self) -> NodeId {
        self.stmt_level = true;
        self.stmt_ended = false;
        let e = self.parse_expr();
        self.stmt_level = false;
        let line = self.loc();
        self.check_target(e);
        match self.lex.token {
            TType::Assign
            | TType::DotAssign
            | TType::PlusEq
            | TType::MinusEq
            | TType::MulEq
            | TType::DivEq
            | TType::ModEq
            | TType::AndEq
            | TType::OrEq
            | TType::XorEq
            | TType::ShlEq
            | TType::ShrEq => {
                let op = self.lex.token;
                self.advance();
                let rhs = self.parse_expr();
                self.expect_context(TType::Semi, "assignment statement");
                let id = self
                    .ast
                    .new_node(NodeKind::Assign { op, lhs: e, rhs }, line);
                return self.ast.finish(id, self.prev_loc());
            }
            TType::Inc | TType::Dec => {
                let op = self.lex.token;
                self.advance();
                self.expect_context(TType::Semi, "increment statement");
                let id = self.ast.new_node(NodeKind::IncDec { op, lhs: e }, line);
                return self.ast.finish(id, self.prev_loc());
            }
            TType::Comma => {
                return self.parse_multi_assign_with_first(e, line);
            }
            _ => {}
        }
        if self.lex.token == TType::Semi {
            self.advance();
            return e;
        }
        if is_block_ended(&self.ast.nodes[e].kind) {
            return e;
        }
        self.fail(format!(
            "';' expected after expression, found '{}'",
            self.tok_str()
        ));
        e
    }
}
