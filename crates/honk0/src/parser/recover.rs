//! Diagnostics and error recovery: reporting failures, expecting tokens, and
//! resynchronizing after a parse error.

use super::Parser;
use crate::ast::{NodeId, NodeKind};
use crate::diag::{Diagnostic, Line};
use crate::token::TType;

/// Whether a token after `excl` begins the operand of an `excl` lend.
pub fn excl_lend_starts(t: TType) -> bool {
    !matches!(
        t,
        TType::Eof
            | TType::RParen
            | TType::RBracket
            | TType::RCurly
            | TType::Comma
            | TType::Semi
            | TType::Colon
            | TType::Dot
            | TType::Assign
            | TType::Arrow
            | TType::FatArrow
    )
}

impl Parser<'_, '_> {
    /// An `excl` lend's operand is a place, `&` of one, or a call (language §9.6);
    /// an `if`, `match`, or block is parsed whole and rejected.
    pub fn parse_excl_operand(&mut self, line: Line) -> NodeId {
        let e = if matches!(
            self.lex.token,
            TType::If | TType::Match | TType::Block | TType::LCurly
        ) {
            let (sl, se) = (self.stmt_level, self.stmt_ended);
            self.stmt_level = false;
            let e = self.parse_expr();
            (self.stmt_level, self.stmt_ended) = (sl, se);
            e
        } else {
            self.parse_unary()
        };
        let place = |k: &NodeKind| {
            matches!(
                k,
                NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
            )
        };
        let ok = match &self.ast.nodes[e].kind {
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => place(&self.ast.nodes[*expr].kind),
            NodeKind::Call { .. } => true,
            k => place(k),
        };
        if !ok {
            let msg = "`excl` lends only a place, `&` of one, or a call returning `excl`";
            self.fail_at(line, msg);
        }
        e
    }

    pub fn fail(&mut self, msg: impl Into<String>) {
        let l = self.loc();
        self.fail_at(l, msg);
    }

    pub fn fail_at(&mut self, l: Line, msg: impl Into<String>) {
        self.had_error = true;
        self.ast
            .report(Diagnostic::new(l.file_idx, l.line, l.col, msg));
        self.stop_if_stuck();
    }

    /// Error recovery that keeps failing without consuming input would loop
    /// forever; past a bound, the rest of the file is skipped.
    fn stop_if_stuck(&mut self) {
        const MAX_FAILS_AT_ONE_TOKEN: u32 = 64;
        if self.lex.tok_pos == self.last_fail_pos {
            self.fails_here += 1;
        } else {
            self.last_fail_pos = self.lex.tok_pos;
            self.fails_here = 0;
        }
        if self.fails_here > MAX_FAILS_AT_ONE_TOKEN {
            self.bail_out = true;
            self.lex.token = TType::Eof;
            self.lex.next = TType::Eof;
            self.lex.pos = self.lex.source.len();
        }
    }

    pub fn expect(&mut self, t: TType) {
        if self.lex.token == t {
            self.advance();
        } else {
            let msg = format!("expected '{}', found '{}'", t.name(), self.tok_str());
            self.fail(msg);
        }
    }

    pub fn expect_context(&mut self, t: TType, context: &str) {
        if self.lex.token == t {
            self.advance();
        } else {
            let msg = format!(
                "expected '{}' in {}, found '{}'",
                t.name(),
                context,
                self.tok_str()
            );
            self.fail(msg);
        }
    }

    pub fn expect_closing_angle(&mut self) {
        if self.lex.token == TType::Shr {
            self.lex.token = TType::Gt;
        } else if self.lex.token == TType::Gt {
            self.advance();
        } else {
            let msg = format!("expected '>', found '{}'", self.tok_str());
            self.fail(msg);
        }
    }

    /// `excl`, `resume`, `unwind`, `become`, `assert`, and `by` are
    /// reserved (§14.1).
    fn reserved_ident(&mut self) -> bool {
        if self.lex.token == TType::Ident
            && matches!(
                self.lex.attr.as_str(),
                "excl" | "resume" | "unwind" | "become" | "assert" | "by"
            )
        {
            let msg = format!("expected identifier, found '{}'", self.lex.attr);
            self.fail(msg);
            self.advance();
            return true;
        }
        false
    }

    pub fn expect_ident(&mut self) -> String {
        if self.reserved_ident() {
            return String::new();
        }
        if self.lex.token == TType::Ident {
            let name = self.lex.attr.clone();
            self.advance();
            name
        } else {
            let msg = format!("expected identifier, found '{}'", self.tok_str());
            self.fail(msg);
            String::new()
        }
    }

    pub fn expect_ident_context(&mut self, context: &str) -> String {
        if self.reserved_ident() {
            return String::new();
        }
        if self.lex.token == TType::Ident {
            let name = self.lex.attr.clone();
            self.advance();
            name
        } else {
            let msg = format!(
                "expected identifier in {}, found '{}'",
                context,
                self.tok_str()
            );
            self.fail(msg);
            String::new()
        }
    }

    pub fn starts_next(&mut self, declaration: bool) -> bool {
        match self.lex.token {
            TType::Let | TType::Var | TType::Extern | TType::Export => true,
            TType::Const => !declaration && self.lex.next == TType::For,
            TType::Fn => self.lex.next == TType::Ident || self.lex.next == TType::ColonColon,
            TType::Import | TType::Namespace | TType::Struct | TType::Enum | TType::Type => {
                declaration
            }
            TType::If
            | TType::Match
            | TType::Loop
            | TType::While
            | TType::For
            | TType::Guard
            | TType::Defer
            | TType::Return
            | TType::Break
            | TType::Continue => !declaration,
            _ => {
                declaration
                    && (self.is_contextual("pub")
                        || self.is_contextual("tracked")
                        || (self.is_contextual("effect") && self.lex.next == TType::Ident)
                        || (self.is_contextual("handler") && self.lex.next == TType::Ident)
                        || self.is_contextual("verified")
                        || self.is_contextual("spec")
                        || self.is_contextual("proof")
                        || self.is_contextual("property"))
            }
        }
    }

    pub fn resync(&mut self) {
        let start_pos = self.lex.tok_pos;
        let mut depth: i32 = 0;
        while self.lex.token != TType::Eof {
            match self.lex.token {
                TType::Semi if depth == 0 => {
                    self.advance();
                    return;
                }
                TType::LCurly => depth += 1,
                TType::RCurly => {
                    if depth > 0 {
                        depth -= 1;
                        if depth == 0 {
                            self.advance();
                            return;
                        }
                    } else {
                        self.advance();
                        return;
                    }
                }
                _ => {
                    if depth == 0 && self.lex.tok_pos != start_pos && self.starts_next(true) {
                        return;
                    }
                }
            }
            self.advance();
        }
    }
}
