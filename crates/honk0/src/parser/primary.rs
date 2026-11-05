use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::token::TType;

impl<'a, 'b> Parser<'a, 'b> {
    pub fn try_parse_tyargs(&mut self) -> Option<Vec<TypeId>> {
        let state = self.lex.save_state();
        let mark = self.ast.mark();
        let diag_len = self.ast.diagnostics.len();
        let warn_len = self.ast.warnings.len();
        let prev_err = self.had_error;
        self.advance();
        let mut tyargs = Vec::new();
        loop {
            let ty = self.parse_type(false);
            if self.ast.diagnostics.len() > diag_len {
                self.had_error = prev_err;
                self.ast.diagnostics.truncate(diag_len);
                self.ast.warnings.truncate(warn_len);
                self.lex.restore_state(state);
                self.ast.drop_since(mark);
                return None;
            }
            tyargs.push(ty);
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
            if self.lex.token == TType::Gt || self.lex.token == TType::Shr {
                break;
            }
        }
        if self.lex.token == TType::Shr {
            self.lex.token = TType::Gt;
        } else if self.lex.token == TType::Gt {
            self.advance();
        } else {
            self.had_error = prev_err;
            self.ast.diagnostics.truncate(diag_len);
            self.ast.warnings.truncate(warn_len);
            self.lex.restore_state(state);
            self.ast.drop_since(mark);
            return None;
        }
        if self.lex.token == TType::LParen || (self.lex.token == TType::LCurly && !self.in_cond) {
            return Some(tyargs);
        }
        if self.lex.token == TType::Dot && !self.in_cond {
            let s2 = self.lex.save_state();
            self.advance();
            if self.lex.token == TType::Ident {
                self.advance();
                if self.lex.token == TType::LCurly {
                    self.lex.restore_state(s2);
                    return Some(tyargs);
                }
            }
            self.lex.restore_state(s2);
        }
        self.had_error = prev_err;
        self.ast.diagnostics.truncate(diag_len);
        self.ast.warnings.truncate(warn_len);
        self.lex.restore_state(state);
        self.ast.drop_since(mark);
        None
    }

    pub fn parse_primary(&mut self) -> NodeId {
        let line = self.loc();
        match self.lex.token {
            TType::IntLit => {
                let (val, attr, is_uns) = (self.lex.ival, self.lex.attr.clone(), self.lex.is_uns);
                self.advance();
                let id = self
                    .ast
                    .new_node(NodeKind::IntLit { val, attr, is_uns }, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::FltLit => {
                let (val, attr) = (self.lex.fval, self.lex.attr.clone());
                self.advance();
                let id = self.ast.new_node(NodeKind::FltLit { val, attr }, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::StrLit => {
                let (val, multiline) = (self.lex.bval.clone(), self.lex.multiline_str);
                self.advance();
                let id = self.ast.new_node(NodeKind::StrLit { val, multiline }, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::True => {
                self.advance();
                let id = self.ast.new_node(NodeKind::BoolLit(true), line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::False => {
                self.advance();
                let id = self.ast.new_node(NodeKind::BoolLit(false), line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::NullLit => {
                self.advance();
                let id = self.ast.new_node(NodeKind::NullLit, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::SelfKw => {
                self.advance();
                let id = self.ast.new_node(NodeKind::SelfRef, line);
                self.ast.finish(id, self.prev_loc())
            }
            TType::Const if self.lex.next == TType::For => self.parse_const_for(line),
            TType::LCurly => self.parse_fun_val(line, false),
            TType::LParen => {
                self.advance();
                let (saved, sl, se) = (self.in_cond, self.stmt_level, self.stmt_ended);
                self.in_cond = false;
                self.stmt_level = false;
                self.stmt_ended = false;
                let e = self.parse_expr();
                self.in_cond = saved;
                self.stmt_level = sl;
                self.stmt_ended = se;
                self.expect_context(TType::RParen, "parenthesized expression");
                e
            }
            TType::LBracket => self.parse_array_lit(line),
            TType::Ident | TType::ColonColon => {
                if self.is_contextual("with")
                    && (self.lex.next == TType::Ident || self.lex.next == TType::ColonColon)
                {
                    return self.parse_with_expr(line);
                }
                let (ns, name) = self.parse_qualified_name();
                if self.lex.token == TType::Lt
                    && let Some(tyargs) = self.try_parse_tyargs()
                {
                    if self.lex.token == TType::LParen {
                        self.advance();
                        let callee = self.ast.new_node(
                            NodeKind::Ident {
                                name: name.clone(),
                                ns: ns.clone(),
                            },
                            line,
                        );
                        self.ast.finish(callee, self.prev_loc());
                        return self.parse_call_rest(callee, tyargs, line);
                    }
                    let t = self.ast.new_type(
                        TypeKind::Unresolved {
                            name: name.clone(),
                            ns: ns.clone(),
                            args: tyargs,
                            varmode: false,
                            expansion_binding: 0,
                            expansion_error: String::new(),
                        },
                        line,
                    );
                    if self.lex.token == TType::Dot {
                        self.advance();
                        let vname = self.expect_ident_context("variant literal");
                        let vt = self.ast.variant_of(t, vname, line);
                        return self.parse_struct_lit_body(vt, line);
                    }
                    return self.parse_struct_lit_body(t, line);
                }
                if self.lex.token == TType::LCurly && !self.in_cond {
                    let t = self.ast.new_type(
                        TypeKind::Unresolved {
                            name: name.clone(),
                            ns: ns.clone(),
                            args: Vec::new(),
                            varmode: false,
                            expansion_binding: 0,
                            expansion_error: String::new(),
                        },
                        line,
                    );
                    return self.parse_struct_lit_body(t, line);
                }
                let id = self.ast.new_node(NodeKind::Ident { name, ns }, line);
                self.ast.finish(id, self.prev_loc())
            }
            _ => {
                self.fail(format!("expression expected, found '{}'", self.tok_str()));
                let id = self.ast.new_node(NodeKind::NullLit, line);
                self.ast.finish(id, self.prev_loc())
            }
        }
    }

    pub fn parse_with_expr(&mut self, line: Line) -> NodeId {
        self.advance();
        let is_handler_kw = self.is_contextual("handler");
        let (ns, name) = if is_handler_kw {
            self.advance();
            (String::new(), String::new())
        } else {
            self.parse_qualified_name()
        };

        let mut inline_tyargs = Vec::new();
        if self.lex.token == TType::Lt {
            self.advance();
            while self.lex.token != TType::Gt
                && self.lex.token != TType::Shr
                && self.lex.token != TType::Eof
            {
                inline_tyargs.push(self.parse_type(false));
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing_angle();
        }

        if self.lex.token == TType::LParen {
            self.advance();
            let mut handler_args = Vec::new();
            while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                handler_args.push(self.parse_expr());
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect(TType::RParen);
            let body = self.parse_block_expr();
            let id = self.ast.new_node(
                NodeKind::WithExpr {
                    handler_name: Ast::qualified_name(&ns, &name),
                    handler_args,
                    inline_tyargs: Vec::new(),
                    inline_members: Vec::new(),
                    is_inline: false,
                    body,
                },
                line,
            );
            return self.ast.finish(id, self.prev_loc());
        }

        if self.lex.token == TType::LCurly {
            let is_inline_members = is_handler_kw
                || self.lex.next == TType::Fn
                || (self.lex.next == TType::Return && self.peek_next_next_type() == TType::LParen);
            if is_inline_members {
                self.expect(TType::LCurly);
                let mut inline_members = Vec::new();
                while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
                    let m_line = self.loc();
                    if self.lex.token == TType::Fn {
                        self.advance();
                    }
                    let name = if self.lex.token == TType::Return {
                        self.advance();
                        "return".to_string()
                    } else {
                        self.expect_ident()
                    };
                    self.expect(TType::LParen);
                    let mut params = Vec::new();
                    while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                        let p_line = self.loc();
                        let is_var = if self.lex.token == TType::Var {
                            self.advance();
                            true
                        } else {
                            false
                        };
                        let is_tracked = if self.is_contextual("tracked") {
                            self.advance();
                            true
                        } else {
                            false
                        };
                        let pname = self.expect_ident();
                        let ty = if self.lex.token == TType::Colon {
                            self.advance();
                            Some(self.parse_type(false))
                        } else {
                            None
                        };
                        params.push(Param {
                            name: pname,
                            ty,
                            default_val: None,
                            is_var,
                            is_tracked,
                            line: p_line,
                        });
                        if self.lex.token != TType::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect(TType::RParen);
                    if self.lex.token == TType::Arrow {
                        self.advance();
                        self.parse_type(false);
                    }
                    let body = self.parse_block_expr();
                    inline_members.push(HandlerMember {
                        name,
                        params,
                        body,
                        line: m_line,
                    });
                }
                self.expect(TType::RCurly);
                let body = self.parse_block_expr();
                let handler_name = if is_handler_kw {
                    String::new()
                } else {
                    Ast::qualified_name(&ns, &name)
                };
                let id = self.ast.new_node(
                    NodeKind::WithExpr {
                        handler_name,
                        handler_args: Vec::new(),
                        inline_tyargs,
                        inline_members,
                        is_inline: true,
                        body,
                    },
                    line,
                );
                return self.ast.finish(id, self.prev_loc());
            } else {
                let body = self.parse_block_expr();
                let id = self.ast.new_node(
                    NodeKind::WithExpr {
                        handler_name: Ast::qualified_name(&ns, &name),
                        handler_args: Vec::new(),
                        inline_tyargs: Vec::new(),
                        inline_members: Vec::new(),
                        is_inline: false,
                        body,
                    },
                    line,
                );
                return self.ast.finish(id, self.prev_loc());
            }
        }

        self.fail(format!(
            "'{{' or '(' expected after with handler, found '{}'",
            self.tok_str()
        ));
        let id = self.ast.new_node(NodeKind::NullLit, line);
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_array_lit(&mut self, line: Line) -> NodeId {
        self.advance();
        let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.in_cond, self.stmt_level, self.stmt_ended) = (false, false, false);
        let (mut elems, mut fill_val, mut fill_count, mut cap_expr) =
            (Vec::new(), None, None, None);
        if self.lex.token == TType::DotDot {
            self.advance();
            cap_expr = Some(self.parse_expr());
        } else if self.lex.token != TType::RBracket {
            let first = self.parse_expr();
            if self.lex.token == TType::Semi {
                self.advance();
                fill_val = Some(first);
                fill_count = Some(self.parse_expr());
            } else {
                elems.push(first);
                while self.lex.token == TType::Comma {
                    self.advance();
                    if self.lex.token == TType::RBracket {
                        break;
                    }
                    elems.push(self.parse_expr());
                }
            }
        }
        self.expect_context(TType::RBracket, "array literal");
        (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
        let id = self.ast.new_node(
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_const_for(&mut self, line: Line) -> NodeId {
        self.parse_const_for_mode(false, false, line)
    }

    pub fn parse_const_for_mode(&mut self, initializers: bool, arms: bool, line: Line) -> NodeId {
        self.expect_context(TType::Const, "const for");
        self.expect_context(TType::For, "const for");
        self.expect_context(TType::Lt, "const for bindings");
        let mut names = Vec::new();
        loop {
            let name = self.expect_ident_context("const for binding");
            if names.contains(&name) {
                self.fail(format!("duplicate const for binding: {name}"));
            }
            names.push(name);
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing_angle();
        self.expect_context(TType::In, "const for");
        let mut constants = Vec::new();
        let mut types = Vec::new();
        let source = if self.lex.token == TType::LBracket {
            self.advance();
            let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
            (self.in_cond, self.stmt_level, self.stmt_ended) = (false, false, false);
            while self.lex.token != TType::RBracket && self.lex.token != TType::Eof {
                constants.push(self.parse_expr());
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_context(TType::RBracket, "const for constant list");
            (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
            ExpansionSource::Constants
        } else {
            let query = self.expect_ident_context("const for source");
            let src = match query.as_str() {
                "fields" => ExpansionSource::Fields,
                "variants" => ExpansionSource::Variants,
                "types" => ExpansionSource::Types,
                _ => {
                    self.fail("const for source must be fields<T>, variants<E>, types<...>, or [constants]");
                    ExpansionSource::Types
                }
            };
            self.expect_context(TType::Lt, "const for source");
            while self.lex.token != TType::Gt
                && self.lex.token != TType::Shr
                && self.lex.token != TType::Eof
            {
                types.push(self.parse_type(false));
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing_angle();
            if src == ExpansionSource::Fields && types.len() != 1 {
                self.fail("fields requires exactly one type");
            }
            if src == ExpansionSource::Variants && types.len() != 1 {
                self.fail("variants requires exactly one type");
            }
            src
        };
        let arity = if matches!(source, ExpansionSource::Fields | ExpansionSource::Variants) {
            2
        } else {
            1
        };
        if names.len() != arity {
            self.fail(format!(
                "const for source requires exactly {arity} binding(s)"
            ));
        }
        let (mut inits, mut arm_list, mut body, mut arm_fragments) =
            (Vec::new(), Vec::new(), None, false);
        if initializers {
            let mut def = false;
            self.parse_init_list(&mut inits, &mut def, true);
        } else if arms {
            arm_fragments = true;
            self.expect_context(TType::LCurly, "const for arms");
            self.parse_arms(&mut arm_list);
            self.expect_context(TType::RCurly, "const for arms");
        } else {
            body = Some(self.parse_block_expr());
        }
        let id = self.ast.new_node(
            NodeKind::ConstFor {
                names,
                source,
                constants,
                types,
                inits,
                arms: arm_list,
                arm_fragments,
                body,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_init_list(
        &mut self,
        inits: &mut Vec<FieldInit>,
        default_all: &mut bool,
        fragment: bool,
    ) {
        let saved = (self.in_cond, self.stmt_level, self.stmt_ended);
        (self.in_cond, self.stmt_level, self.stmt_ended) = (false, false, false);
        self.expect_context(TType::LCurly, "constructor initializers");
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            if self.lex.token == TType::DotDot {
                self.advance();
                if fragment {
                    self.fail(
                        "trailing .. belongs to the whole constructor, not a const for fragment",
                    );
                }
                *default_all = true;
                break;
            }
            if self.lex.token == TType::Const && self.lex.next == TType::For {
                let cf = self.parse_const_for_mode(true, false, self.loc());
                inits.push(FieldInit {
                    name: String::new(),
                    val: cf,
                    from_default: false,
                    expansion_binding: 0,
                    accessor_owner: None,
                });
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
                continue;
            }
            let mut name = String::new();
            if self.lex.token == TType::Ident && self.lex.next == TType::Colon {
                name = self.lex.attr.clone();
                self.advance();
                self.advance();
            }
            let val = self.parse_expr();
            inits.push(FieldInit {
                name,
                val,
                from_default: false,
                expansion_binding: 0,
                accessor_owner: None,
            });
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        self.expect_context(TType::RCurly, "struct literal");
        (self.in_cond, self.stmt_level, self.stmt_ended) = saved;
    }

    pub fn parse_struct_lit_body(&mut self, ty: TypeId, line: Line) -> NodeId {
        let mut inits = Vec::new();
        let mut default_all = false;
        self.parse_init_list(&mut inits, &mut default_all, false);
        let mut named_count = 0;
        for fi in &inits {
            if matches!(self.ast.nodes[fi.val].kind, NodeKind::ConstFor { .. }) {
                let id = self.ast.new_node(
                    NodeKind::StructLit {
                        ty,
                        inits,
                        default_all,
                    },
                    line,
                );
                return self.ast.finish(id, self.prev_loc());
            }
            if !fi.name.is_empty() {
                named_count += 1;
            }
        }
        if named_count > 0 && named_count != inits.len() {
            self.fail("struct literal mixes named and positional initializers");
        }
        let id = self.ast.new_node(
            NodeKind::StructLit {
                ty,
                inits,
                default_all,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }

    pub fn parse_fun_val(&mut self, line: Line, _has_explicit_params: bool) -> NodeId {
        self.expect_context(TType::LCurly, "function value");
        let (mut params, mut explicit_params) = (Vec::new(), false);
        if self.lex.token == TType::Ident || self.lex.token == TType::Var {
            let state = self.lex.save_state();
            let mark = self.ast.mark();
            let diag_len = self.ast.diagnostics.len();
            let warn_len = self.ast.warnings.len();
            let prev_err = self.had_error;
            let mut tentative_params: Vec<Param> = Vec::new();
            let (mut ok, mut dup) = (true, None);
            loop {
                let is_var = if self.lex.token == TType::Var {
                    self.advance();
                    true
                } else {
                    false
                };
                if self.lex.token != TType::Ident {
                    ok = false;
                    break;
                }
                let (p_line, pname) = (self.loc(), self.lex.attr.clone());
                for p in &tentative_params {
                    if p.name == pname && dup.is_none() {
                        dup = Some((p_line, pname.clone()));
                    }
                }
                self.advance();
                let ty = if self.lex.token == TType::Colon {
                    self.advance();
                    let t = self.parse_type(false);
                    if self.ast.diagnostics.len() > diag_len {
                        ok = false;
                        break;
                    }
                    Some(t)
                } else {
                    None
                };
                tentative_params.push(Param {
                    name: pname,
                    ty,
                    default_val: None,
                    is_var,
                    is_tracked: false,
                    line: p_line,
                });
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            if ok && self.lex.token == TType::FatArrow {
                self.advance();
                if let Some((dup_line, dup_name)) = dup {
                    self.fail_at(dup_line, format!("duplicate parameter name: {dup_name}"));
                }
                params = tentative_params;
                explicit_params = true;
            } else {
                self.had_error = prev_err;
                self.ast.diagnostics.truncate(diag_len);
                self.ast.warnings.truncate(warn_len);
                self.lex.restore_state(state);
                self.ast.drop_since(mark);
            }
        }
        let body = self.parse_block_body(line);
        let id = self.ast.new_node(
            NodeKind::FunVal {
                params,
                explicit_params,
                body,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }
}
