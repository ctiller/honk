mod fstr;
mod literals;

use crate::ast::Ast;
use crate::diag::{Diagnostic, Line};
use crate::token::TType;

#[derive(Debug, Clone)]
pub struct LexerState {
    pub pos: usize,
    pub tok_pos: usize,
    pub line_start_pos: usize,
    pub tok_line_start: usize,
    pub curline: usize,
    pub tokline: usize,
    pub token: TType,
    pub next: TType,
    pub attr: String,
    pub nextattr: String,
    pub bval: Vec<u8>,
    pub nextbval: Vec<u8>,
    pub ival: i64,
    pub nextival: i64,
    pub is_uns: bool,
    pub nextis_uns: bool,
    pub fval: f64,
    pub nextfval: f64,
    pub multiline_str: bool,
    pub nextmultiline_str: bool,
    pub leading_doc: String,
    pub next_doc: String,
    pub prev_line: usize,
    pub prev_col: usize,
    pub next_tok_pos: usize,
    pub next_tok_line_start: usize,
    pub next_tokline: usize,
}

#[derive(Clone)]
pub struct Lexer<'a> {
    pub source: &'a [u8],
    pub src_str: &'a str,
    pub pos: usize,
    pub tok_pos: usize,
    pub line_start_pos: usize,
    pub tok_line_start: usize,
    pub curline: usize,
    pub tokline: usize,
    pub file_idx: usize,
    pub token: TType,
    pub next: TType,
    pub attr: String,
    pub nextattr: String,
    pub bval: Vec<u8>,
    pub nextbval: Vec<u8>,
    pub ival: i64,
    pub nextival: i64,
    pub is_uns: bool,
    pub nextis_uns: bool,
    pub fval: f64,
    pub nextfval: f64,
    pub multiline_str: bool,
    pub nextmultiline_str: bool,
    pub leading_doc: String,
    pub next_doc: String,
    pub prev_line: usize,
    pub prev_col: usize,
    pub next_tok_pos: usize,
    pub next_tok_line_start: usize,
    pub next_tokline: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(
        source: &'a str,
        file_idx: usize,
        mut start_offset: usize,
        start_line: usize,
        ast: &mut Ast,
    ) -> Self {
        if source.as_bytes().get(start_offset..start_offset + 3) == Some(&[0xEF, 0xBB, 0xBF]) {
            start_offset += 3;
        }
        let mut l = Self {
            source: source.as_bytes(),
            src_str: source,
            pos: start_offset,
            tok_pos: start_offset,
            line_start_pos: start_offset,
            tok_line_start: start_offset,
            curline: start_line,
            tokline: start_line,
            file_idx,
            token: TType::Eof,
            next: TType::Eof,
            attr: String::new(),
            nextattr: String::new(),
            bval: Vec::new(),
            nextbval: Vec::new(),
            ival: 0,
            nextival: 0,
            is_uns: false,
            nextis_uns: false,
            fval: 0.0,
            nextfval: 0.0,
            multiline_str: false,
            nextmultiline_str: false,
            leading_doc: String::new(),
            next_doc: String::new(),
            prev_line: start_line,
            prev_col: 1,
            next_tok_pos: start_offset,
            next_tok_line_start: start_offset,
            next_tokline: start_line,
        };
        l.next_tok(ast);
        l.advance(ast);
        l
    }

    pub fn loc(&self) -> Line {
        let col = self.tok_pos.saturating_sub(self.tok_line_start) + 1;
        Line::new(self.tokline, self.file_idx, col)
    }

    pub fn prev_loc(&self) -> Line {
        Line::new(self.prev_line, self.file_idx, self.prev_col)
    }

    pub fn tok_end_col(&self) -> usize {
        let col = self.tok_pos.saturating_sub(self.tok_line_start) + 1;
        col + self.attr.len().max(1)
    }

    pub fn advance(&mut self, ast: &mut Ast) {
        self.prev_line = self.tokline;
        self.prev_col = self.tok_pos.saturating_sub(self.tok_line_start) + 1;
        self.token = self.next;
        self.attr = std::mem::take(&mut self.nextattr);
        self.bval = std::mem::take(&mut self.nextbval);
        self.ival = self.nextival;
        self.is_uns = self.nextis_uns;
        self.fval = self.nextfval;
        self.multiline_str = self.nextmultiline_str;
        self.leading_doc = std::mem::take(&mut self.next_doc);
        self.tok_pos = self.next_tok_pos;
        self.tok_line_start = self.next_tok_line_start;
        self.tokline = self.next_tokline;
        self.next_tok(ast);
    }

    pub fn peek_next_next_type(&self, ast: &mut Ast) -> TType {
        let mut clone = self.clone();
        let diags_len = ast.diagnostics.len();
        clone.next_tok(ast);
        let peeked = clone.next;
        ast.diagnostics.truncate(diags_len);
        peeked
    }

    pub fn save_state(&self) -> LexerState {
        LexerState {
            pos: self.pos,
            tok_pos: self.tok_pos,
            line_start_pos: self.line_start_pos,
            tok_line_start: self.tok_line_start,
            curline: self.curline,
            tokline: self.tokline,
            token: self.token,
            next: self.next,
            attr: self.attr.clone(),
            nextattr: self.nextattr.clone(),
            bval: self.bval.clone(),
            nextbval: self.nextbval.clone(),
            ival: self.ival,
            nextival: self.nextival,
            is_uns: self.is_uns,
            nextis_uns: self.nextis_uns,
            fval: self.fval,
            nextfval: self.nextfval,
            multiline_str: self.multiline_str,
            nextmultiline_str: self.nextmultiline_str,
            leading_doc: self.leading_doc.clone(),
            next_doc: self.next_doc.clone(),
            prev_line: self.prev_line,
            prev_col: self.prev_col,
            next_tok_pos: self.next_tok_pos,
            next_tok_line_start: self.next_tok_line_start,
            next_tokline: self.next_tokline,
        }
    }

    pub fn restore_state(&mut self, s: LexerState) {
        self.pos = s.pos;
        self.tok_pos = s.tok_pos;
        self.line_start_pos = s.line_start_pos;
        self.tok_line_start = s.tok_line_start;
        self.curline = s.curline;
        self.tokline = s.tokline;
        self.token = s.token;
        self.next = s.next;
        self.attr = s.attr;
        self.nextattr = s.nextattr;
        self.bval = s.bval;
        self.nextbval = s.nextbval;
        self.ival = s.ival;
        self.nextival = s.nextival;
        self.is_uns = s.is_uns;
        self.nextis_uns = s.nextis_uns;
        self.fval = s.fval;
        self.nextfval = s.nextfval;
        self.multiline_str = s.multiline_str;
        self.nextmultiline_str = s.nextmultiline_str;
        self.leading_doc = s.leading_doc;
        self.next_doc = s.next_doc;
        self.prev_line = s.prev_line;
        self.prev_col = s.prev_col;
        self.next_tok_pos = s.next_tok_pos;
        self.next_tok_line_start = s.next_tok_line_start;
        self.next_tokline = s.next_tokline;
    }

    pub fn error(&self, ast: &mut Ast, msg: impl Into<String>) {
        let col = self.next_tok_pos.saturating_sub(self.next_tok_line_start) + 1;
        let end_col = col + self.nextattr.len().max(1);
        ast.report(Diagnostic {
            file_idx: self.file_idx,
            line: self.next_tokline,
            col,
            end_line: self.next_tokline,
            end_col,
            message: msg.into(),
            ..Default::default()
        });
    }

    pub fn error_at(&self, ast: &mut Ast, line: usize, col: usize, msg: impl Into<String>) {
        ast.report(Diagnostic {
            file_idx: self.file_idx,
            line,
            col,
            end_line: line,
            end_col: col + 1,
            message: msg.into(),
            ..Default::default()
        });
    }

    pub fn error_range(
        &self,
        ast: &mut Ast,
        line: usize,
        col: usize,
        end_col: usize,
        msg: impl Into<String>,
    ) {
        ast.report(Diagnostic {
            file_idx: self.file_idx,
            line,
            col,
            end_line: line,
            end_col: end_col.max(col + 1),
            message: msg.into(),
            ..Default::default()
        });
    }

    fn set_tok(&mut self, tok: TType, start: usize) {
        self.next = tok;
        self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
            .unwrap_or("")
            .to_string();
        self.nextival = 0;
        self.nextis_uns = false;
        self.nextfval = 0.0;
        self.nextmultiline_str = false;
    }

    fn match2(&mut self, next: u8, then: TType, other: TType, start: usize) {
        if self.pos < self.source.len() && self.source[self.pos] == next {
            self.pos += 1;
            self.set_tok(then, start);
        } else {
            self.set_tok(other, start);
        }
    }

    fn take_byte(&mut self, b: u8) -> bool {
        if self.pos < self.source.len() && self.source[self.pos] == b {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn take_bytes(&mut self, bs: &[u8]) -> bool {
        if self.source[self.pos..].starts_with(bs) {
            self.pos += bs.len();
            true
        } else {
            false
        }
    }

    pub fn next_tok(&mut self, ast: &mut Ast) {
        let mut doc_start_line = 0;
        let mut doc_buf = String::new();

        'outer: loop {
            while self.pos < self.source.len() {
                let b = self.source[self.pos];
                if b == b' ' || b == b'\t' || b == b'\r' {
                    self.pos += 1;
                } else if b == b'\n' {
                    self.pos += 1;
                    self.curline += 1;
                    self.line_start_pos = self.pos;
                } else {
                    break;
                }
            }

            self.next_tok_pos = self.pos;
            self.next_tok_line_start = self.line_start_pos;
            self.next_tokline = self.curline;

            if doc_start_line != 0 && doc_start_line + 1 == self.curline {
                self.next_doc = doc_buf.clone();
            } else {
                self.next_doc.clear();
            }

            if self.pos >= self.source.len() {
                self.next = TType::Eof;
                self.nextattr.clear();
                self.nextival = 0;
                self.nextis_uns = false;
                self.nextfval = 0.0;
                self.nextmultiline_str = false;
                return;
            }

            let start = self.pos;
            let c = self.source[self.pos];
            self.pos += 1;

            if c == b'/' {
                if self.pos < self.source.len() && self.source[self.pos] == b'/' {
                    let own = self.source[self.line_start_pos..start]
                        .iter()
                        .all(|&b| b == b' ' || b == b'\t');
                    let cstart = start;
                    while self.pos < self.source.len() && self.source[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                    let mut cend = self.pos;
                    if cend > cstart && self.source[cend - 1] == b'\r' {
                        cend -= 1;
                    }
                    if own {
                        if doc_start_line != 0 && doc_start_line + 1 == self.curline {
                            doc_buf.push('\n');
                        } else {
                            doc_buf.clear();
                        }
                        if let Ok(s) = std::str::from_utf8(&self.source[cstart..cend]) {
                            doc_buf.push_str(s);
                        }
                        doc_start_line = self.curline;
                    }
                    continue 'outer;
                }
                if self.pos < self.source.len() && self.source[self.pos] == b'*' {
                    self.pos += 1;
                    let mut nest = 1;
                    let cline = self.curline;
                    let ccol = start.saturating_sub(self.line_start_pos) + 1;
                    while nest > 0 {
                        if self.pos >= self.source.len() {
                            self.error_at(ast, cline, ccol, "unterminated /* comment");
                            self.next = TType::Eof;
                            return;
                        }
                        let b = self.source[self.pos];
                        self.pos += 1;
                        if b == b'\n' {
                            self.curline += 1;
                            self.line_start_pos = self.pos;
                        } else if b == b'*'
                            && self.pos < self.source.len()
                            && self.source[self.pos] == b'/'
                        {
                            self.pos += 1;
                            nest -= 1;
                        } else if b == b'/'
                            && self.pos < self.source.len()
                            && self.source[self.pos] == b'*'
                        {
                            self.pos += 1;
                            nest += 1;
                        }
                    }
                    continue 'outer;
                }
                self.match2(b'=', TType::DivEq, TType::Div, start);
                return;
            }

            match c {
                b'(' => self.set_tok(TType::LParen, start),
                b')' => self.set_tok(TType::RParen, start),
                b'[' => self.set_tok(TType::LBracket, start),
                b']' => self.set_tok(TType::RBracket, start),
                b'{' => self.set_tok(TType::LCurly, start),
                b'}' => self.set_tok(TType::RCurly, start),
                b',' => self.set_tok(TType::Comma, start),
                b';' => self.set_tok(TType::Semi, start),
                b'?' => self.set_tok(TType::Question, start),
                b'~' => self.set_tok(TType::BitNot, start),
                b'*' => self.match2(b'=', TType::MulEq, TType::Mul, start),
                b'%' => self.match2(b'=', TType::ModEq, TType::Mod, start),
                b'^' => self.match2(b'=', TType::XorEq, TType::Xor, start),
                b'!' => self.match2(b'=', TType::Neq, TType::Not, start),
                b':' => self.match2(b':', TType::ColonColon, TType::Colon, start),
                b'.' => {
                    if self.take_byte(b'.') {
                        self.set_tok(TType::DotDot, start);
                    } else if self.take_bytes(b"==") {
                        self.set_tok(TType::DotEq, start);
                    } else if self.take_bytes(b"!=") {
                        self.set_tok(TType::DotNeq, start);
                    } else {
                        self.match2(b'=', TType::DotAssign, TType::Dot, start);
                    }
                }
                b'+' => {
                    if self.take_byte(b'+') {
                        self.set_tok(TType::Inc, start);
                    } else {
                        self.match2(b'=', TType::PlusEq, TType::Plus, start);
                    }
                }
                b'-' => {
                    if self.take_byte(b'-') {
                        self.set_tok(TType::Dec, start);
                    } else if self.take_byte(b'=') {
                        self.set_tok(TType::MinusEq, start);
                    } else {
                        self.match2(b'>', TType::Arrow, TType::Minus, start);
                    }
                }
                b'=' => {
                    if self.take_byte(b'=') {
                        self.set_tok(TType::Eq, start);
                    } else {
                        self.match2(b'>', TType::FatArrow, TType::Assign, start);
                    }
                }
                b'<' => {
                    if self.take_bytes(b"<=") {
                        self.set_tok(TType::ShlEq, start);
                    } else if self.take_byte(b'<') {
                        self.set_tok(TType::Shl, start);
                    } else {
                        self.match2(b'=', TType::LtEq, TType::Lt, start);
                    }
                }
                b'>' => {
                    if self.take_bytes(b">=") {
                        self.set_tok(TType::ShrEq, start);
                    } else if self.take_byte(b'>') {
                        self.set_tok(TType::Shr, start);
                    } else {
                        self.match2(b'=', TType::GtEq, TType::Gt, start);
                    }
                }
                b'&' => {
                    if self.take_byte(b'&') {
                        self.set_tok(TType::AndAnd, start);
                    } else {
                        self.match2(b'=', TType::AndEq, TType::BitAnd, start);
                    }
                }
                b'|' => {
                    if self.take_byte(b'|') {
                        self.set_tok(TType::OrOr, start);
                    } else {
                        self.match2(b'=', TType::OrEq, TType::BitOr, start);
                    }
                }
                b'\'' => self.lex_char_literal(ast, start),
                b'"' => {
                    if self.pos + 1 < self.source.len()
                        && self.source[self.pos] == b'"'
                        && self.source[self.pos + 1] == b'"'
                    {
                        self.pos += 2;
                        self.lex_raw_string(ast, start);
                    } else {
                        self.lex_regular_string(ast, start);
                    }
                }
                b'0'..=b'9' => self.lex_number(ast, start, c),
                b'f' if self.source.get(self.pos) == Some(&b'"') => self.lex_fstring(ast, start),
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.lex_ident(start, c),
                _ => {
                    let col = start.saturating_sub(self.next_tok_line_start) + 1;
                    self.error_at(
                        ast,
                        self.next_tokline,
                        col,
                        format!("unexpected character: '{}'", c as char),
                    );
                }
            }
            return;
        }
    }

    fn lex_ident(&mut self, _start: usize, c: u8) {
        let mut id_bytes = Vec::new();
        id_bytes.push(c);
        while self.pos < self.source.len() {
            let b = self.source[self.pos];
            if b.is_ascii_alphanumeric() || b == b'_' {
                id_bytes.push(b);
                self.pos += 1;
            } else {
                break;
            }
        }
        let name = std::str::from_utf8(&id_bytes).unwrap_or("");
        let tok = match name {
            "import" => TType::Import,
            "namespace" => TType::Namespace,
            "struct" => TType::Struct,
            "enum" => TType::Enum,
            "type" => TType::Type,
            "fn" => TType::Fn,
            "export" => TType::Export,
            "let" => TType::Let,
            "var" => TType::Var,
            "extern" => TType::Extern,
            "const" => TType::Const,
            "pad" => TType::Pad,
            "if" => TType::If,
            "else" => TType::Else,
            "while" => TType::While,
            "for" => TType::For,
            "in" => TType::In,
            "loop" => TType::Loop,
            "block" => TType::Block,
            "guard" => TType::Guard,
            "match" => TType::Match,
            "defer" => TType::Defer,
            "return" => TType::Return,
            "break" => TType::Break,
            "continue" => TType::Continue,
            "as" => TType::As,
            "true" => TType::True,
            "false" => TType::False,
            "null" => TType::NullLit,
            "self" => TType::SelfKw,
            "bool" => TType::TBool,
            "varint" => TType::TVarint,
            "i8" => TType::TI8,
            "i16" => TType::TI16,
            "i32" => TType::TI32,
            "i64" => TType::TI64,
            "u8" => TType::TU8,
            "u16" => TType::TU16,
            "u32" => TType::TU32,
            "u64" => TType::TU64,
            "f32" => TType::TF32,
            "f64" => TType::TF64,
            _ => TType::Ident,
        };
        self.next = tok;
        self.nextattr = name.to_string();
        self.nextival = 0;
        self.nextis_uns = false;
        self.nextfval = 0.0;
        self.nextmultiline_str = false;
    }
}
