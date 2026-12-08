//! Evidence written after a statement's `;` or as a postfix mark (proofs
//! §4.7, §4.8; language §14.1), and the proof statements that take it:
//! `assert`, loop contracts, `calc` steps, and `discharge`.

use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::token::TType;

impl Parser<'_, '_> {
    pub fn at_mark(&self) -> bool {
        matches!(self.lex.token, TType::MarkCheck | TType::MarkFuzz)
    }

    /// The `by` block a mark at the token stands for: the one `by
    /// runtime_check()` or `by fuzz()` gives (proofs §4.7).
    fn parse_mark_block(&mut self) -> NodeId {
        let at = self.loc();
        let name = if self.lex.token == TType::MarkCheck {
            "runtime_check"
        } else {
            "fuzz"
        };
        self.advance();
        let end = self.prev_loc();
        let ns = self.current_ns.clone();
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: name.to_string(),
                ns,
            },
            at,
        );
        self.ast.finish(callee, end);
        let call = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args: Vec::new(),
                trailing: None,
            },
            at,
        );
        self.ast.finish(call, end);
        let b = self.ast.new_node(
            NodeKind::Block {
                stmts: vec![call],
                tail: None,
                broken_at: 0,
            },
            at,
        );
        self.ast.finish(b, end)
    }

    /// `e⚠️` or `e🎲` after a postfix expression: the node `e by
    /// runtime_check()` or `e by fuzz()` builds. A mark ends no statement.
    pub fn parse_postfix_mark(&mut self, e: NodeId) -> NodeId {
        let at = self.loc();
        let by_block = self.parse_mark_block();
        let id = self
            .ast
            .new_node(NodeKind::ProofBy { expr: e, by_block }, at);
        let id = self.ast.finish(id, self.prev_loc());
        self.last_mark = Some(id);
        id
    }

    /// Whether statement `e` ended at its own `}` or evidence call, so a
    /// `;` after it is redundant (language §2.3).
    pub fn ended_by_block(&self, e: NodeId) -> bool {
        crate::parser::stmt::is_block_ended(&self.ast.nodes[e].kind) && self.last_mark != Some(e)
    }

    /// A mark at an assignment target is erased: honk0 checks no proofs.
    pub fn erase_target_mark(&self, e: NodeId) -> NodeId {
        match self.ast.nodes[e].kind {
            NodeKind::ProofBy { expr, .. } if self.last_mark == Some(e) => expr,
            _ => e,
        }
    }

    /// The statement evidence after a `;` just read (`semi`, language
    /// §14.1): a `by` block or call, or a mark.
    pub fn parse_stmt_evidence(&mut self) -> Option<NodeId> {
        if self.at_mark() {
            return Some(self.parse_mark_block());
        }
        if !self.is_contextual("by") {
            return None;
        }
        self.advance();
        if !matches!(self.lex.token, TType::LCurly | TType::Ident) {
            self.fail(format!(
                "expected a block or a proof call after 'by', found '{}'",
                self.tok_str()
            ));
            return None;
        }
        Some(self.parse_by_block())
    }

    /// Statement evidence on a declaration, assignment, `++`/`--`, or
    /// expression statement is parsed and erased: honk0 checks no proofs.
    pub fn skip_stmt_evidence(&mut self) {
        self.parse_stmt_evidence();
    }

    /// `by` or a mark after a redundant `;` is a parse error (§14.1).
    pub fn reject_redundant_evidence(&mut self) {
        if self.at_mark() || self.is_contextual("by") {
            self.fail("evidence cannot follow a redundant ';' (§2.3, §14.1)");
            self.parse_stmt_evidence();
        }
    }

    /// Whether the token starts `discharge ident ;` (language §14.1).
    pub fn starts_discharge(&mut self) -> bool {
        self.is_contextual("discharge")
            && self.lex.next == TType::Ident
            && self.peek_next_next_type() == TType::Semi
    }

    /// `discharge p;` parses, then is rejected until it is implemented.
    pub fn parse_discharge_stmt(&mut self) {
        let line = self.loc();
        self.advance();
        self.expect_ident();
        self.expect(TType::Semi);
        self.parse_stmt_evidence();
        self.not_implemented(line, "a discharge statement");
    }

    fn not_implemented(&mut self, at: Line, what: &str) {
        let msg = format!("{what} is not implemented yet (proofs §4.8)");
        self.ast.surface.deferred.push((at, msg));
    }

    /// `invariant P;` or `decreases D;` at the head of a loop body (§6.4);
    /// its statement evidence is the claim's, as `P by E` is (§14.1).
    pub fn parse_loop_contract(&mut self, line: Line, is_inv: bool, contract_ok: bool) -> NodeId {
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
        let mut expr = self.parse_expr();
        self.expect(TType::Semi);
        if matches!(self.ast.nodes[expr].kind, NodeKind::ProofBy { .. }) {
            self.not_implemented(line, "evidence before a loop contract's ';'");
        } else if let Some(by_block) = self.parse_stmt_evidence() {
            let at = self.ast.nodes[by_block].line;
            expr = self.ast.new_node(NodeKind::ProofBy { expr, by_block }, at);
            expr = self.ast.finish(expr, self.prev_loc());
        }
        let id = self
            .ast
            .new_node(NodeKind::ContractStmt(Contract { kind, expr, line }), line);
        self.ast.finish(id, self.prev_loc())
    }

    /// `assert P;` with its statement evidence; a `by` before the `;` is
    /// part of `P` (language §14.1).
    pub fn parse_assert(&mut self, line: Line) -> NodeId {
        self.advance();
        let saved = (self.stmt_level, self.stmt_ended);
        (self.stmt_level, self.stmt_ended) = (false, false);
        let expr = self.parse_expr();
        (self.stmt_level, self.stmt_ended) = saved;
        self.expect(TType::Semi);
        let by_block = self.parse_stmt_evidence();
        let id = self
            .ast
            .new_node(NodeKind::AssertStmt { expr, by_block }, line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_calc(&mut self, line: Line) -> NodeId {
        self.advance();
        self.expect(TType::LCurly);
        let mut steps = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let step_line = self.loc();
            let (lhs, op, rhs) = match self.lex.token {
                TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt => {
                    let op = self.lex.token;
                    self.advance();
                    (None, op, self.parse_expr())
                }
                _ => {
                    let mut e = self.parse_expr();
                    if let NodeKind::ProofBy { expr, .. } = self.ast.nodes[e].kind {
                        self.not_implemented(step_line, "evidence before a calc step's ';'");
                        e = expr;
                    }
                    match self.ast.nodes[e].kind {
                        NodeKind::Binary { op, lhs, rhs }
                            if matches!(
                                op,
                                TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt
                            ) =>
                        {
                            (Some(lhs), op, rhs)
                        }
                        _ => {
                            self.fail(
                                "comparison operator (==, <=, <, >=, >) expected in calc step",
                            );
                            match self.ast.nodes[e].kind {
                                NodeKind::Binary { lhs, rhs, .. } => (Some(lhs), TType::Eq, rhs),
                                _ => (None, TType::Eq, e),
                            }
                        }
                    }
                }
            };
            let mut by_block = None;
            if self.lex.token == TType::Semi {
                self.advance();
                by_block = self.parse_stmt_evidence();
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
            self.reject_redundant_evidence();
        }
        let id = self.ast.new_node(NodeKind::CalcStmt(steps), line);
        self.ast.finish(id, self.prev_loc())
    }
}
