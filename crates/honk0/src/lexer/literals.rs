use super::Lexer;
use crate::ast::Ast;
use crate::token::TType;

unsafe extern "C" {
    fn strtod(nptr: *const std::ffi::c_char, endptr: *mut *mut std::ffi::c_char) -> f64;
}

fn parse_c_double(s: &str) -> f64 {
    let cs = std::ffi::CString::new(s).expect("a hex float literal holds no NUL");
    unsafe { strtod(cs.as_ptr(), std::ptr::null_mut()) }
}

impl<'a> Lexer<'a> {
    pub(super) fn lex_escape(&mut self, ast: &mut Ast, start: usize) -> Option<u8> {
        if self.pos >= self.source.len() {
            return None;
        }
        let esc = self.source[self.pos];
        self.pos += 1;
        match esc {
            b'n' => Some(b'\n'),
            b't' => Some(b'\t'),
            b'r' => Some(b'\r'),
            b'0' => Some(0),
            b'\\' => Some(b'\\'),
            b'"' => Some(b'"'),
            b'\'' => Some(b'\''),
            b'x' => {
                if self.pos + 1 >= self.source.len()
                    || !self.source[self.pos].is_ascii_hexdigit()
                    || !self.source[self.pos + 1].is_ascii_hexdigit()
                {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(
                        ast,
                        self.next_tokline,
                        col,
                        "\\x escape requires two hex digits",
                    );
                    Some(0)
                } else {
                    let h1 = (self.source[self.pos] as char).to_digit(16).unwrap() as u8;
                    let h2 = (self.source[self.pos + 1] as char).to_digit(16).unwrap() as u8;
                    self.pos += 2;
                    Some((h1 << 4) | h2)
                }
            }
            _ => {
                // At the backslash.
                let col = self.col_of(self.pos - 2, self.next_tok_line_start);
                let _ = start;
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    format!("unknown escape sequence: \\{}", esc as char),
                );
                Some(esc)
            }
        }
    }

    pub(super) fn lex_raw_string(&mut self, ast: &mut Ast, start: usize) {
        let mut q = self.pos;
        while q < self.source.len()
            && (self.source[q] == b' ' || self.source[q] == b'\t' || self.source[q] == b'\r')
        {
            q += 1;
        }
        let is_ml = q < self.source.len() && self.source[q] == b'\n';

        if !is_ml {
            self.nextmultiline_str = false;
            let mut sval = String::new();
            while self.pos + 2 < self.source.len()
                && !(self.source[self.pos] == b'"'
                    && self.source[self.pos + 1] == b'"'
                    && self.source[self.pos + 2] == b'"')
            {
                // A CRLF's `\r` is text until its `\n` stops the literal here.
                if self.source[self.pos] == b'\n' {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(
                        ast,
                        self.next_tokline,
                        col,
                        "a multi-line string's text starts on the line after its opening \"\"\"",
                    );
                    self.next = TType::StrLit;
                    self.nextbval = sval.as_bytes().to_vec();
                    self.nextattr = sval;
                    return;
                }
                sval.push(self.source[self.pos] as char);
                self.pos += 1;
            }
            if self.pos + 2 >= self.source.len() {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(ast, self.next_tokline, col, "unterminated \"\"\" string");
            } else {
                self.pos += 3;
            }
            self.next = TType::StrLit;
            self.nextbval = sval.as_bytes().to_vec();
            self.nextattr = sval;
            return;
        }

        self.nextmultiline_str = true;
        let first = q + 1;
        let mut close = first;
        while close + 2 < self.source.len()
            && !(self.source[close] == b'"'
                && self.source[close + 1] == b'"'
                && self.source[close + 2] == b'"')
        {
            close += 1;
        }
        if close + 2 >= self.source.len() {
            let col = self.col_of(start, self.next_tok_line_start);
            self.error_at(ast, self.next_tokline, col, "unterminated \"\"\" string");
            self.next = TType::StrLit;
            self.nextbval.clear();
            self.nextattr.clear();
            return;
        }

        let mut closestart = close;
        while closestart > first && self.source[closestart - 1] != b'\n' {
            closestart -= 1;
        }
        let margin = &self.source[closestart..close];
        let nl_count = self.source[first..closestart]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        let closing_line = self.curline + 1 + nl_count;

        if margin.iter().any(|&b| b != b' ' && b != b'\t') {
            let col = self.col_of(close, closestart);
            self.error_at(
                ast,
                closing_line,
                col,
                "only indentation may come before the closing \"\"\" of a multi-line string",
            );
        }

        self.curline += 1;
        let mut sval = String::new();
        let mut l = first;

        while l < closestart {
            self.line_start_pos = l;
            let mut e = l;
            while e < closestart && self.source[e] != b'\n' {
                e += 1;
            }
            let mut text = &self.source[l..e];
            if !text.is_empty() && text[text.len() - 1] == b'\r' {
                text = &text[..text.len() - 1];
            }
            if l != first {
                sval.push('\n');
            }
            if text.starts_with(margin) {
                if let Ok(s) = std::str::from_utf8(&text[margin.len()..]) {
                    sval.push_str(s);
                }
            } else if text.iter().any(|&b| b != b' ' && b != b'\t') {
                let mut bad = l;
                while bad - l < margin.len() && bad < e && self.source[bad] == margin[bad - l] {
                    bad += 1;
                }
                let bad_col = self.col_of(bad, l);
                self.error_at(ast, self.curline, bad_col, "a line of a multi-line string must start with the indentation of its closing \"\"\"");
            }
            self.curline += 1;
            l = e + 1;
        }

        self.curline = closing_line;
        self.line_start_pos = closestart;
        self.pos = close + 3;
        self.next = TType::StrLit;
        self.nextbval = sval.as_bytes().to_vec();
        self.nextattr = sval;
    }

    pub(super) fn lex_regular_string(&mut self, ast: &mut Ast, start: usize) {
        self.nextmultiline_str = false;
        let mut bytes = Vec::new();
        while self.pos < self.source.len() && self.source[self.pos] != b'"' {
            let b = self.source[self.pos];
            if b == b'\n' {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(ast, self.next_tokline, col, "unterminated string literal");
                self.next = TType::StrLit;
                self.nextattr = String::from_utf8_lossy(&bytes).into_owned();
                self.nextbval = bytes;
                return;
            }
            if b == b'\\' {
                self.pos += 1;
                if let Some(esc) = self.lex_escape(ast, start) {
                    bytes.push(esc);
                } else {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(ast, self.next_tokline, col, "unterminated string literal");
                    self.next = TType::StrLit;
                    self.nextattr = String::from_utf8_lossy(&bytes).into_owned();
                    self.nextbval = bytes;
                    return;
                }
            } else {
                bytes.push(b);
                self.pos += 1;
            }
        }
        if self.pos >= self.source.len() {
            let col = self.col_of(start, self.next_tok_line_start);
            self.error_at(ast, self.next_tokline, col, "unterminated string literal");
        } else {
            self.pos += 1;
        }
        self.next = TType::StrLit;
        self.nextattr = String::from_utf8_lossy(&bytes).into_owned();
        self.nextbval = bytes;
    }

    pub(super) fn lex_char_literal(&mut self, ast: &mut Ast, start: usize) {
        if self.pos < self.source.len()
            && (self.source[self.pos].is_ascii_alphabetic() || self.source[self.pos] == b'_')
        {
            let mut end = self.pos + 1;
            while end < self.source.len()
                && (self.source[end].is_ascii_alphanumeric() || self.source[end] == b'_')
            {
                end += 1;
            }
            if end >= self.source.len() || self.source[end] != b'\'' {
                self.pos = end;
                self.next = TType::Lifetime;
                self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
                    .unwrap_or("")
                    .to_string();
                return;
            }
        }
        if self.pos < self.source.len() && self.source[self.pos] == b'\'' {
            let col = self.col_of(start, self.next_tok_line_start);
            self.error_at(ast, self.next_tokline, col, "empty character literal");
            self.pos += 1;
            self.next = TType::IntLit;
            self.nextival = 0;
            self.nextis_uns = false;
            self.nextattr = "''".to_string();
            return;
        }

        let val = if self.pos < self.source.len() && self.source[self.pos] == b'\\' {
            self.pos += 1;
            if let Some(esc) = self.lex_escape(ast, start) {
                esc as i64
            } else {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    "unterminated character literal",
                );
                0
            }
        } else if self.pos < self.source.len() {
            let b = self.source[self.pos];
            if b == b'\n' {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    "unterminated character literal",
                );
                0
            } else {
                // The source is a `str` and `pos` follows the ASCII `'`.
                let ch = self.src_str[self.pos..].chars().next().unwrap();
                self.pos += ch.len_utf8();
                ch as u32 as i64
            }
        } else {
            let col = self.col_of(start, self.next_tok_line_start);
            self.error_at(
                ast,
                self.next_tokline,
                col,
                "unterminated character literal",
            );
            0
        };

        if self.pos >= self.source.len() || self.source[self.pos] != b'\'' {
            let col = self.col_of(start, self.next_tok_line_start);
            self.error_at(
                ast,
                self.next_tokline,
                col,
                "unterminated character literal",
            );
        } else {
            self.pos += 1;
        }

        self.next = TType::IntLit;
        self.nextival = val;
        self.nextis_uns = false;
        self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
            .unwrap_or("")
            .to_string();
    }

    pub(super) fn parse_suffix(&mut self, ast: &mut Ast) -> Option<String> {
        if self.pos >= self.source.len()
            || (!self.source[self.pos].is_ascii_alphabetic() && self.source[self.pos] != b'_')
        {
            return None;
        }
        let sstart = self.pos;
        while self.pos < self.source.len()
            && (self.source[self.pos].is_ascii_alphanumeric() || self.source[self.pos] == b'_')
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.source[sstart..self.pos])
            .unwrap_or("")
            .to_string();
        match s.as_str() {
            "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "f32" | "f64" => Some(s),
            _ => {
                let col = self.col_of(sstart, self.next_tok_line_start);
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    format!("invalid numeric suffix: {s}"),
                );
                None
            }
        }
    }

    pub(super) fn lex_number(&mut self, ast: &mut Ast, start: usize, c: u8) {
        if c == b'0'
            && self.pos < self.source.len()
            && (self.source[self.pos] == b'x' || self.source[self.pos] == b'X')
        {
            self.pos += 1;
            let mut digits = String::new();
            while self.pos < self.source.len() {
                let b = self.source[self.pos];
                if b.is_ascii_hexdigit() {
                    digits.push(b as char);
                    self.pos += 1;
                } else if b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    "hexadecimal literal has no digits",
                );
            }

            let mut is_hex_float = false;
            if self.pos < self.source.len()
                && self.source[self.pos] == b'.'
                && self.pos + 1 < self.source.len()
                && self.source[self.pos + 1].is_ascii_hexdigit()
            {
                is_hex_float = true;
                self.pos += 1;
                while self.pos < self.source.len()
                    && (self.source[self.pos].is_ascii_hexdigit() || self.source[self.pos] == b'_')
                {
                    self.pos += 1;
                }
            }
            if self.pos < self.source.len()
                && (self.source[self.pos] == b'p' || self.source[self.pos] == b'P')
            {
                is_hex_float = true;
                self.pos += 1;
                if self.pos < self.source.len()
                    && (self.source[self.pos] == b'+' || self.source[self.pos] == b'-')
                {
                    self.pos += 1;
                }
                let exp_start = self.pos;
                while self.pos < self.source.len()
                    && (self.source[self.pos].is_ascii_digit() || self.source[self.pos] == b'_')
                {
                    self.pos += 1;
                }
                if self.pos == exp_start {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(
                        ast,
                        self.next_tokline,
                        col,
                        "exponent digits expected in hex float",
                    );
                }
            } else if is_hex_float {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(
                    ast,
                    self.next_tokline,
                    col,
                    "hex float requires a p exponent",
                );
            }

            if is_hex_float {
                let text = std::str::from_utf8(&self.source[start..self.pos]).unwrap_or("");
                let clean: String = text.chars().filter(|&ch| ch != '_').collect();
                let _ = self.parse_suffix(ast);
                self.next = TType::FltLit;
                self.nextfval = parse_c_double(&clean);
                self.nextattr = text.to_string();
                return;
            }

            let val = match u64::from_str_radix(&digits, 16) {
                Ok(v) => v,
                Err(_) => {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(ast, self.next_tokline, col, "integer literal overflow");
                    0
                }
            };
            let suf = self.parse_suffix(ast);
            let is_uns = suf
                .as_deref()
                .map_or(val > i64::MAX as u64, |s| s.starts_with('u'));
            self.next = TType::IntLit;
            self.nextival = val as i64;
            self.nextis_uns = is_uns;
            self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
                .unwrap_or("")
                .to_string();
            return;
        }

        if c == b'0'
            && self.pos < self.source.len()
            && (self.source[self.pos] == b'b' || self.source[self.pos] == b'B')
        {
            self.pos += 1;
            let mut digits = String::new();
            while self.pos < self.source.len() {
                let b = self.source[self.pos];
                if b == b'0' || b == b'1' {
                    digits.push(b as char);
                    self.pos += 1;
                } else if b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                let col = self.col_of(start, self.next_tok_line_start);
                self.error_at(ast, self.next_tokline, col, "binary literal has no digits");
            }
            let val = match u64::from_str_radix(&digits, 2) {
                Ok(v) => v,
                Err(_) => {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(ast, self.next_tokline, col, "integer literal overflow");
                    0
                }
            };
            let suf = self.parse_suffix(ast);
            let is_uns = suf
                .as_deref()
                .map_or(val > i64::MAX as u64, |s| s.starts_with('u'));
            self.next = TType::IntLit;
            self.nextival = val as i64;
            self.nextis_uns = is_uns;
            self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
                .unwrap_or("")
                .to_string();
            return;
        }

        let mut digits = String::new();
        digits.push(c as char);
        while self.pos < self.source.len() {
            let b = self.source[self.pos];
            if b.is_ascii_digit() {
                digits.push(b as char);
                self.pos += 1;
            } else if b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }

        let mut is_float = false;
        if self.pos < self.source.len()
            && self.source[self.pos] == b'.'
            && self.pos + 1 < self.source.len()
            && self.source[self.pos + 1].is_ascii_digit()
        {
            is_float = true;
            self.pos += 1;
            while self.pos < self.source.len()
                && (self.source[self.pos].is_ascii_digit() || self.source[self.pos] == b'_')
            {
                self.pos += 1;
            }
        }

        if self.pos < self.source.len()
            && (self.source[self.pos] == b'e' || self.source[self.pos] == b'E')
        {
            let has_exp =
                if self.pos + 1 < self.source.len() && self.source[self.pos + 1].is_ascii_digit() {
                    true
                } else {
                    self.pos + 2 < self.source.len()
                        && (self.source[self.pos + 1] == b'+' || self.source[self.pos + 1] == b'-')
                        && self.source[self.pos + 2].is_ascii_digit()
                };

            if has_exp {
                is_float = true;
                self.pos += 1;
                if self.source[self.pos] == b'+' || self.source[self.pos] == b'-' {
                    self.pos += 1;
                }
                while self.pos < self.source.len()
                    && (self.source[self.pos].is_ascii_digit() || self.source[self.pos] == b'_')
                {
                    self.pos += 1;
                }
            }
        }

        let num_end = self.pos;
        let suf = self.parse_suffix(ast);

        if is_float || matches!(suf.as_deref(), Some("f32" | "f64")) {
            let clean: String = std::str::from_utf8(&self.source[start..num_end])
                .unwrap_or("")
                .chars()
                .filter(|&ch| ch != '_')
                .collect();
            let fval = parse_c_double(&clean);
            self.next = TType::FltLit;
            self.nextfval = fval;
            self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
                .unwrap_or("")
                .to_string();
        } else {
            let val = match digits.parse::<u64>() {
                Ok(v) => v,
                Err(_) => {
                    let col = self.col_of(start, self.next_tok_line_start);
                    self.error_at(ast, self.next_tokline, col, "integer literal overflow");
                    0
                }
            };
            let is_uns = suf
                .as_deref()
                .map_or(val > i64::MAX as u64, |s| s.starts_with('u'));
            self.next = TType::IntLit;
            self.nextival = val as i64;
            self.nextis_uns = is_uns;
            self.nextattr = std::str::from_utf8(&self.source[start..self.pos])
                .unwrap_or("")
                .to_string();
        }
    }
}
