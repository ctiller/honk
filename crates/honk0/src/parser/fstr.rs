//! Interpolated literals (language §2.2, §3.7). `f"a {x} b"` parses to a
//! call of the `str` builtin over its parts, recorded in `Ast::fliterals`
//! so `print(f"…")` and `format(out, f"…")` can take the parts directly.

use super::Parser;
use crate::ast::{NodeId, NodeKind};
use crate::diag::Line;
use crate::token::TType;

/// How many Unicode scalar values the UTF-8 bytes hold: a column count
/// (tools §7.2).
fn scalars(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b & 0xC0 != 0x80).count()
}

/// Tools §7.2's limit: a literal of more than 255 parts may be refused.
const FSTR_PARTS_LIMIT: &str =
    "an interpolated literal has more than 255 parts, the limit (tools §7.2)";

fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

impl<'a, 'b> Parser<'a, 'b> {
    fn fstr_text(&mut self, bytes: Vec<u8>, line: Line, parts: &mut Vec<NodeId>) {
        if bytes.is_empty() {
            return;
        }
        let id = self.ast.new_node(
            NodeKind::StrLit {
                val: bytes,
                multiline: false,
            },
            line,
        );
        parts.push(self.ast.finish(id, line));
    }

    pub fn parse_fstr(&mut self, line: Line) -> NodeId {
        let raw = self.lex.attr.clone().into_bytes();
        let base = self.lex.ival as usize;
        let (tline, tstart) = (self.lex.tokline, self.lex.tok_line_start);
        self.advance();
        let mut parts = Vec::new();
        let mut text = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            let b = raw[i];
            match b {
                b'\\' if i + 1 < raw.len() => {
                    let e = raw[i + 1];
                    // The escape's own column: the literal is on one line,
                    // after `f"`.
                    let at = Line {
                        col: line.col + 2 + scalars(&raw[..i]),
                        ..line
                    };
                    i += 2;
                    text.push(match e {
                        b'n' => b'\n',
                        b't' => b'\t',
                        b'r' => b'\r',
                        b'0' => 0,
                        b'x' if i + 1 < raw.len() => {
                            let v = hex(raw[i]).zip(hex(raw[i + 1])).map(|(h, l)| (h << 4) | l);
                            i += 2;
                            match v {
                                Some(v) => v,
                                None => {
                                    self.fail_at(at, "\\x escape requires two hex digits");
                                    0
                                }
                            }
                        }
                        b'\\' | b'"' | b'\'' => e,
                        _ => {
                            self.fail_at(at, format!("unknown escape sequence: \\{}", e as char));
                            e
                        }
                    });
                }
                b'{' if raw.get(i + 1) == Some(&b'{') => {
                    text.push(b'{');
                    i += 2;
                }
                b'}' if raw.get(i + 1) == Some(&b'}') => {
                    text.push(b'}');
                    i += 2;
                }
                b'}' => {
                    self.fail_at(
                        line,
                        "a lone '}' in an interpolated literal is written '}}'",
                    );
                    i += 1;
                }
                b'{' => {
                    self.fstr_text(std::mem::take(&mut text), line, &mut parts);
                    let hole = Line {
                        col: line.col + 2 + scalars(&raw[..i]),
                        ..line
                    };
                    let (e, end) = self.parse_fstr_expr(base + i + 1, tline, tstart, hole);
                    parts.push(e);
                    i = end.saturating_sub(base) + 1;
                }
                _ => {
                    text.push(b);
                    i += 1;
                }
            }
        }
        self.fstr_text(text, line, &mut parts);
        if parts.len() > 255 {
            self.fail_at(line, FSTR_PARTS_LIMIT);
        }
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: "str".into(),
                ns: String::new(),
            },
            line,
        );
        self.ast.finish(callee, line);
        let id = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args: parts,
                trailing: None,
            },
            line,
        );
        self.ast.surface.fliterals.insert(id);
        self.ast.finish(id, self.prev_loc())
    }

    /// Parses the expression at `offset` up to its closing `}`; returns it
    /// and the brace's source offset.
    fn parse_fstr_expr(
        &mut self,
        offset: usize,
        tline: usize,
        tstart: usize,
        line: Line,
    ) -> (NodeId, usize) {
        let close = self.lex.fstr_close(offset);
        let sub = self.lex.sub_lexer(offset, close, tline, tstart, self.ast);
        let saved = std::mem::replace(&mut self.lex, sub);
        let flags = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.in_cond, self.stmt_level, self.stmt_ended) = (false, false, false);
        let e = if self.lex.token == TType::RCurly {
            self.fail_at(line, "an interpolated literal's '{}' holds no expression");
            let id = self.ast.new_node(NodeKind::NullLit, line);
            self.ast.finish(id, line)
        } else {
            self.parse_expr()
        };
        if self.lex.token != TType::RCurly {
            self.fail(format!(
                "expected '}}' in interpolated literal, found '{}'",
                self.tok_str()
            ));
        }
        let end = self.lex.tok_pos;
        (self.in_cond, self.stmt_level, self.stmt_ended) = flags;
        self.lex = saved;
        (e, end)
    }
}

impl<'a, 'b> Parser<'a, 'b> {
    /// `program main(args: …)`: the system supplies `args` (language
    /// §11.3), so main takes no C parameters and binds them first thing.
    pub fn bind_main_args(&mut self, fn_id: usize) {
        let params = std::mem::take(&mut self.ast.functions[fn_id].params);
        let Some(body) = self.ast.functions[fn_id].body else {
            return;
        };
        let Some(p) = params.first() else {
            return;
        };
        let line = p.line;
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: "program_args".into(),
                ns: "platform".into(),
            },
            line,
        );
        self.ast.finish(callee, line);
        let call = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args: Vec::new(),
                trailing: None,
            },
            line,
        );
        self.ast.finish(call, line);
        let decl = self.ast.new_node(
            NodeKind::VarDecl {
                is_var: false,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![p.name.clone()],
                ns: String::new(),
                ty: None,
                inits: vec![call],
                doc: String::new(),
            },
            line,
        );
        self.ast.finish(decl, line);
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            stmts.insert(0, decl);
        }
        self.ast.surface.main_args.insert(fn_id, (p.clone(), decl));
    }
}
