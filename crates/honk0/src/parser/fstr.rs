//! Interpolated literals (language §2.2, §3.7). `f"a {x} b"` parses to a
//! call of the `str` builtin over its parts, recorded in `Ast::fliterals`
//! so `print(f"…")` and `format(out, f"…")` can take the parts directly.

use super::Parser;
use crate::ast::{ArrayKind, IntStorage, NodeId, NodeKind, TypeId, TypeKind};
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
        let flags = (self.in_cond, self.stmt_level, self.stmt_ended, self.in_by);
        (self.in_cond, self.stmt_level, self.stmt_ended, self.in_by) = (false, false, false, false);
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
        (self.in_cond, self.stmt_level, self.stmt_ended, self.in_by) = flags;
        self.lex = saved;
        (e, end)
    }
}

/// The hidden locals `program main` copies its arguments through: `#`
/// keeps them out of any program's reach, as with `result#1`.
const MAIN_ARGS_OWNER: &str = "args#own";
const MAIN_ARGS_EACH: &str = "args#each";

impl<'a, 'b> Parser<'a, 'b> {
    /// `program main(args: …)`: the system supplies `args` (language
    /// §11.3), so main takes no C parameters and binds them first thing,
    /// copying `platform::program_args()`'s slices into a hidden owner so
    /// `args` takes its declared type:
    ///     var args#own: const u8[:][>..] = [];
    ///     for args#each in platform::program_args() { args#own.push(args#each); }
    ///     let args: <declared> = args#own[..];
    /// A body that never names `args` gets none of it, so an unused `args`
    /// takes no data stack. `first` is where the body's nodes and types
    /// start: it and the declarations nested in it are all after.
    pub fn bind_main_args(&mut self, fn_id: usize, first: (NodeId, TypeId)) {
        let params = std::mem::take(&mut self.ast.functions[fn_id].params);
        let Some(body) = self.ast.functions[fn_id].body else {
            return;
        };
        let Some(p) = params.first() else {
            return;
        };
        if !self.names_since(&p.name, first) {
            self.ast
                .surface
                .main_args
                .insert(fn_id, (p.clone(), Vec::new()));
            return;
        }
        let line = p.line;
        let byte = self.ast.new_type(TypeKind::PrimInt(IntStorage::U8), line);
        let text = self.ast.slice_of(byte, line);
        self.ast.types[text].cq = true;
        let own_ty = self.ast.new_type(
            TypeKind::Array {
                akind: ArrayKind::Grow,
                sub: text,
                size_expr: None,
                len_storage: None,
                size: -1,
            },
            line,
        );
        let empty = self.gen_node(
            NodeKind::ArrayLit {
                elems: Vec::new(),
                fill_val: None,
                fill_count: None,
                cap_expr: None,
            },
            line,
        );
        let own = self.gen_decl(true, MAIN_ARGS_OWNER, Some(own_ty), empty, line);
        let source = self.gen_call("program_args", "platform", Vec::new(), line);
        let item = self.gen_ident(MAIN_ARGS_EACH, "", line);
        let push = self.gen_method(MAIN_ARGS_OWNER, "push", vec![item], line);
        let loop_body = self.gen_node(
            NodeKind::Block {
                stmts: vec![push],
                tail: None,
                broken_at: -1,
            },
            line,
        );
        let copy = self.gen_node(
            NodeKind::ForLoop {
                by_ref: false,
                var: MAIN_ARGS_EACH.into(),
                idx_var: String::new(),
                idx_at: line,
                var_type: None,
                idx_type: None,
                iter: source,
                body: loop_body,
            },
            line,
        );
        let owner = self.gen_ident(MAIN_ARGS_OWNER, "", line);
        let view = self.gen_node(
            NodeKind::SliceExpr {
                obj: owner,
                lo: None,
                hi: None,
                lo_from_end: false,
                hi_from_end: false,
            },
            line,
        );
        let decl = self.gen_decl(false, &p.name, p.ty, view, line);
        let generated = vec![own, copy, decl];
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            stmts.splice(0..0, generated.iter().copied());
        }
        self.ast
            .surface
            .main_args
            .insert(fn_id, (p.clone(), generated));
    }

    /// Whether a node or type made since `first` names `name`.
    fn names_since(&self, name: &str, first: (NodeId, TypeId)) -> bool {
        let node = |k: &NodeKind| matches!(k, NodeKind::Ident { name: n, .. } if n == name);
        let ty = |t: &crate::ast::TypeExpr| {
            t.ix.as_ref().is_some_and(|ix| ix.name == name)
                || matches!(&t.kind, TypeKind::Ref { pool_name, .. } if pool_name == name)
        };
        self.ast.nodes[first.0..].iter().any(|n| node(&n.kind))
            || self.ast.types[first.1..].iter().any(ty)
    }

    fn gen_node(&mut self, kind: NodeKind, line: Line) -> NodeId {
        let id = self.ast.new_node(kind, line);
        self.ast.finish(id, line)
    }

    fn gen_ident(&mut self, name: &str, ns: &str, line: Line) -> NodeId {
        let kind = NodeKind::Ident {
            name: name.into(),
            ns: ns.into(),
        };
        self.gen_node(kind, line)
    }

    /// `ns::name(args)`.
    fn gen_call(&mut self, name: &str, ns: &str, args: Vec<NodeId>, line: Line) -> NodeId {
        let callee = self.gen_ident(name, ns, line);
        self.gen_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args,
                trailing: None,
            },
            line,
        )
    }

    /// `var.method(args)` on a local.
    fn gen_method(&mut self, var: &str, method: &str, args: Vec<NodeId>, line: Line) -> NodeId {
        let obj = self.gen_ident(var, "", line);
        let callee = self.gen_node(
            NodeKind::Dot {
                obj,
                name: method.into(),
                ns: self.current_ns.clone(),
                incomplete: false,
            },
            line,
        );
        self.gen_node(
            NodeKind::Call {
                callee,
                tyargs: Vec::new(),
                args,
                trailing: None,
            },
            line,
        )
    }

    /// `let name: ty = init;`, or `var` when `is_var`.
    fn gen_decl(
        &mut self,
        is_var: bool,
        name: &str,
        ty: Option<TypeId>,
        init: NodeId,
        line: Line,
    ) -> NodeId {
        self.gen_node(
            NodeKind::VarDecl {
                is_var,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![name.into()],
                ns: String::new(),
                ty,
                inits: vec![init],
                doc: String::new(),
            },
            line,
        )
    }
}
