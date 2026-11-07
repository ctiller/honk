//! Interpolated literals `f"..."` (language §2.2): the lexer finds the
//! literal's extent; the parser splits it into text and expressions.

use super::Lexer;
use crate::ast::Ast;
use crate::token::TType;

impl<'a> Lexer<'a> {
    /// At `f` with `self.pos` on the opening quote. Yields an `FStrLit`
    /// whose `attr` is the raw content and `ival` its source offset.
    pub(super) fn lex_fstring(&mut self, ast: &mut Ast, start: usize) {
        self.pos += 1;
        let content = self.pos;
        let mut depth = 0usize;
        let src = self.source;
        let mut ok = false;
        while self.pos < src.len() {
            let b = src[self.pos];
            if b == b'\n' {
                break;
            }
            if depth == 0 {
                match b {
                    b'"' => {
                        ok = true;
                        break;
                    }
                    b'\\' => self.pos += 2,
                    b'{' if src.get(self.pos + 1) == Some(&b'{') => self.pos += 2,
                    b'}' if src.get(self.pos + 1) == Some(&b'}') => self.pos += 2,
                    b'{' => {
                        depth = 1;
                        self.pos += 1;
                    }
                    _ => self.pos += 1,
                }
                continue;
            }
            match b {
                b'"' | b'\'' => {
                    self.pos += 1;
                    while self.pos < src.len() && src[self.pos] != b && src[self.pos] != b'\n' {
                        if src[self.pos] == b'\\' {
                            self.pos += 1;
                        }
                        self.pos += 1;
                    }
                    self.pos += 1;
                }
                b'{' => {
                    depth += 1;
                    self.pos += 1;
                }
                b'}' => {
                    depth -= 1;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
        let end = self.pos.min(src.len());
        if !ok {
            let col = start.saturating_sub(self.next_tok_line_start) + 1;
            self.error_at(
                ast,
                self.next_tokline,
                col,
                "unterminated interpolated literal",
            );
        } else {
            self.pos += 1;
        }
        self.next = TType::FStrLit;
        self.nextattr = String::from_utf8_lossy(&src[content..end]).into_owned();
        self.nextbval = Vec::new();
        self.nextival = content as i64;
        self.nextis_uns = false;
        self.nextfval = 0.0;
        self.nextmultiline_str = false;
    }

    /// The offset just past the `}` matching the `{` before `from`.
    pub fn fstr_close(&self, from: usize) -> usize {
        let src = self.source;
        let (mut p, mut depth) = (from, 1usize);
        while p < src.len() && src[p] != b'\n' {
            match src[p] {
                b'"' | b'\'' => {
                    let q = src[p];
                    p += 1;
                    while p < src.len() && src[p] != q && src[p] != b'\n' {
                        if src[p] == b'\\' {
                            p += 1;
                        }
                        p += 1;
                    }
                }
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return p + 1;
                    }
                }
                _ => {}
            }
            p += 1;
        }
        p.min(src.len())
    }

    /// A lexer over the same source starting at `offset`, on `line` whose
    /// first byte is at `line_start`: for an interpolated expression.
    pub fn sub_lexer(
        &self,
        offset: usize,
        end: usize,
        line: usize,
        line_start: usize,
        ast: &mut Ast,
    ) -> Self {
        let mut l = self.clone();
        l.source = &self.source[..end];
        l.src_str = &self.src_str[..end];
        l.pos = offset;
        l.tok_pos = offset;
        l.line_start_pos = line_start;
        l.tok_line_start = line_start;
        l.next_tok_line_start = line_start;
        l.curline = line;
        l.tokline = line;
        l.next_tokline = line;
        l.prev_line = line;
        l.token = TType::Eof;
        l.next = TType::Eof;
        l.next_tok(ast);
        l.advance(ast);
        l
    }
}
