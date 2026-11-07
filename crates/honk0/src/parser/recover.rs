//! Diagnostics and error recovery: reporting failures, expecting tokens, and
//! resynchronizing after a parse error.

use super::Parser;
use crate::diag::{Diagnostic, Line};
use crate::token::TType;

impl Parser<'_, '_> {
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

    pub fn fail_at_span(
        &mut self,
        l: Line,
        end_line: usize,
        end_col: usize,
        msg: impl Into<String>,
    ) {
        self.had_error = true;
        let mut d = Diagnostic::new(l.file_idx, l.line, l.col, msg);
        d.end_line = end_line;
        d.end_col = end_col;
        self.ast.report(d);
        self.stop_if_stuck();
    }

    pub fn warn_at(&mut self, l: Line, msg: impl Into<String>) {
        self.ast
            .warn(Diagnostic::new(l.file_idx, l.line, l.col, msg));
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

    /// `excl`, `resume`, `unwind`, and `become` are reserved (§14.1).
    fn reserved_ident(&mut self) -> bool {
        if self.lex.token == TType::Ident
            && matches!(
                self.lex.attr.as_str(),
                "excl" | "resume" | "unwind" | "become"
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

    pub fn can_recover_at_semi(&self) -> bool {
        self.block_depth == 0
    }

    pub fn starts_next(&mut self, declaration: bool) -> bool {
        match self.lex.token {
            TType::Let | TType::Var | TType::Const | TType::Extern | TType::Export => true,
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

    pub fn skip_body(&mut self) {
        let mut depth: i32 = 1;
        while self.lex.token != TType::Eof && depth > 0 {
            match self.lex.token {
                TType::LCurly => depth += 1,
                TType::RCurly => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                }
                _ => {
                    if depth == 1 && self.starts_next(true) {
                        return;
                    }
                }
            }
            self.advance();
        }
    }
}
