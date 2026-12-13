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
        self.block_evidence(e, by_block);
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

    /// A mark on an assignment target (proofs §4.7) stays a ProofBy, which
    /// erasing proofs unwraps to the place; on a plain name it covers no
    /// obligation.
    pub fn unmark_target(&mut self, e: NodeId) -> NodeId {
        if self.last_mark != Some(e) {
            return e;
        }
        if let NodeKind::ProofBy { expr, by_block } = self.ast.nodes[e].kind
            && matches!(self.ast.nodes[expr].kind, NodeKind::Ident { .. })
        {
            self.covers_nothing(
                by_block,
                "evidence covers no obligation: nothing here demands it",
            );
            return expr;
        }
        e
    }

    /// Evidence on a block is an error (proofs §4.8): it attaches to the
    /// construct demanding it, `{ let m = n; m⚠️ }`.
    pub fn block_evidence(&mut self, e: NodeId, by_block: NodeId) {
        if matches!(self.ast.nodes[e].kind, NodeKind::Block { .. }) {
            self.covers_nothing(
                by_block,
                "a block takes no evidence: attach it to the construct demanding it",
            );
        }
        // (the inner evidence owns e's obligations, proofs §4.8)
        if matches!(self.ast.nodes[e].kind, NodeKind::ProofBy { .. }) {
            self.covers_nothing(
                by_block,
                "evidence covers no obligation: nothing here demands it",
            );
        }
    }

    fn covers_nothing(&mut self, ev: NodeId, what: &str) {
        let at = self.ast.nodes[ev].line;
        let msg = format!("{what} (proofs §4.8)");
        self.ast.surface.deferred.push((at, msg));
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

    /// Statement evidence on a declaration or expression statement covers
    /// no obligation of the statement's own (proofs §4.8): an error,
    /// reported after parsing.
    pub fn reject_stmt_evidence(&mut self) {
        if let Some(ev) = self.parse_stmt_evidence() {
            self.covers_nothing(
                ev,
                "statement evidence covers no obligation of a declaration or expression statement",
            );
        }
    }

    /// The statement evidence after an assignment's or `++`/`--`'s `;`, if
    /// any, on statement `st`: `st` wrapped in a ProofBy that erasing
    /// proofs unwraps as it does expression evidence, its `by` block noted
    /// in `stmt_evid` for the evidence judge (typecheck/evidence_judge.rs).
    pub fn stmt_evidence_for(&mut self, st: NodeId) -> NodeId {
        let ev = self.parse_stmt_evidence();
        self.with_stmt_evidence(st, ev)
    }

    pub fn with_stmt_evidence(&mut self, st: NodeId, ev: Option<NodeId>) -> NodeId {
        let Some(by_block) = ev else { return st };
        self.ast.surface.stmt_evid.insert(by_block);
        let at = self.ast.nodes[st].line;
        let pb = self
            .ast
            .new_node(NodeKind::ProofBy { expr: st, by_block }, at);
        self.ast.finish(pb, self.prev_loc())
    }

    /// Statement evidence on a destructuring assignment: not defined yet.
    pub fn destructure_evidence(&mut self) {
        let line = self.loc();
        if self.parse_stmt_evidence().is_some() {
            self.not_implemented(line, "statement evidence on a destructuring assignment");
        }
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

    /// `discharge p;` (proofs §4.1): the call `p.#discharge()`, which moves
    /// `p` in to drop it (erase_proofs/discharge.rs), with its statement
    /// evidence.
    pub fn parse_discharge_stmt(&mut self) -> NodeId {
        let line = self.loc();
        self.advance();
        let at_p = self.loc();
        let name = self.expect_ident();
        self.expect(TType::Semi);
        let ns = self.current_ns.clone();
        let p = self.ast.new_node(NodeKind::Ident { name, ns }, at_p);
        let p = self.ast.finish(p, at_p);
        let callee = self.ast.new_node(
            NodeKind::Dot {
                obj: p,
                name: crate::erase_proofs::DISCHARGE.to_owned(),
                ns: String::new(),
                incomplete: false,
            },
            at_p,
        );
        let callee = self.ast.finish(callee, at_p);
        let call = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args: Vec::new(),
                trailing: None,
            },
            line,
        );
        let call = self.ast.finish(call, self.prev_loc());
        self.stmt_evidence_for(call)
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
        let saved_by = std::mem::replace(&mut self.in_by, false);
        self.expect(TType::LCurly);
        let mut steps = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let step_line = self.loc();
            let (lhs, op, rhs) = match self.lex.token {
                TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt => {
                    let op = self.lex.token;
                    self.advance();
                    let r = self.parse_expr();
                    let r = match self.ast.nodes[r].kind {
                        NodeKind::ProofBy { expr, by_block } => {
                            self.calc_rhs_evidence(expr, Some(by_block))
                        }
                        _ => r,
                    };
                    (None, op, r)
                }
                _ => {
                    let mut e = self.parse_expr();
                    let mut ev = None;
                    if let NodeKind::ProofBy { expr, by_block } = self.ast.nodes[e].kind {
                        ev = Some(by_block);
                        e = expr;
                    }
                    match self.ast.nodes[e].kind {
                        NodeKind::Binary { op, lhs, rhs }
                            if matches!(
                                op,
                                TType::Eq | TType::LtEq | TType::Lt | TType::GtEq | TType::Gt
                            ) =>
                        {
                            (Some(lhs), op, self.calc_rhs_evidence(rhs, ev))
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
        self.in_by = saved_by;
        if self.lex.token == TType::Semi {
            self.advance();
            self.reject_redundant_evidence();
        }
        let id = self.ast.new_node(NodeKind::CalcStmt(steps), line);
        self.ast.finish(id, self.prev_loc())
    }

    /// Evidence before a calc step's `;` (language §14.1): expression
    /// evidence on the step's right side, covering its operations (proofs
    /// §4.8); on a name or literal it covers nothing.
    fn calc_rhs_evidence(&mut self, rhs: NodeId, ev: Option<NodeId>) -> NodeId {
        let Some(by_block) = ev else { return rhs };
        if spec_quiet(self.ast, rhs) {
            self.covers_nothing(
                by_block,
                "evidence covers no obligation: nothing here demands it",
            );
            return rhs;
        }
        let at = self.ast.nodes[by_block].line;
        let pb = self.ast.new_node(
            NodeKind::ProofBy {
                expr: rhs,
                by_block,
            },
            at,
        );
        self.ast.finish(pb, self.prev_loc())
    }
}

/// Whether spec expression `e` raises nothing (proofs §4.6): names and
/// literals, and operators other than `/` and `%` on such operands, which in
/// spec code neither wrap nor overflow.
fn spec_quiet(ast: &Ast, e: NodeId) -> bool {
    quiet_syntax(ast, e)
        || match ast.nodes[e].kind {
            NodeKind::Binary { op, lhs, rhs } => {
                !matches!(op, TType::Div | TType::Mod)
                    && spec_quiet(ast, lhs)
                    && spec_quiet(ast, rhs)
            }
            NodeKind::Unary { expr, .. } => spec_quiet(ast, expr),
            _ => false,
        }
}

/// Whether `e` is a name, a literal, or a field of one: no operation.
fn quiet_syntax(ast: &Ast, e: NodeId) -> bool {
    match &ast.nodes[e].kind {
        NodeKind::Ident { .. }
        | NodeKind::IntLit { .. }
        | NodeKind::FltLit { .. }
        | NodeKind::BoolLit(_)
        | NodeKind::StrLit { .. } => true,
        NodeKind::Dot { obj, .. } => quiet_syntax(ast, *obj),
        _ => false,
    }
}
