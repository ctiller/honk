use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::parser::fndecl::*;
use crate::token::TType;

impl<'a, 'b> Parser<'a, 'b> {
    pub fn parse_top(&mut self) {
        let mut decl_seen = false;
        while self.lex.token != TType::Eof {
            if self.lex.token == TType::Namespace {
                self.advance();
                if !self.file_ns.is_empty() {
                    self.fail("namespace declared twice in this file");
                }
                if decl_seen {
                    self.fail("the namespace declaration must precede all declarations");
                }
                if self.lex.token != TType::Ident {
                    self.fail("expected identifier in namespace declaration");
                } else {
                    let mut ns_parts = vec![self.expect_ident_context("namespace declaration")];
                    while self.lex.token == TType::ColonColon || self.lex.token == TType::Dot {
                        self.advance();
                        ns_parts.push(self.expect_ident_context("namespace declaration"));
                    }
                    self.file_ns = ns_parts.join("::");
                    self.current_ns = self.file_ns.clone();
                }
                self.expect(TType::Semi);
                continue;
            }

            let is_pub_import = self.is_contextual("pub") && self.lex.next == TType::Import;
            if is_pub_import || self.lex.token == TType::Import {
                if is_pub_import {
                    self.advance();
                }
                let line = self.loc();
                self.advance();
                self.parse_import_stmt(line);
                continue;
            }

            decl_seen = true;
            let mark = self.ast.mark();
            let diag_before = self.ast.diagnostics.len();
            let pos_before = self.lex.tok_pos;
            if self.parse_top_decl(false).is_none() {
                if self.ast.diagnostics.len() > diag_before {
                    self.ast.drop_since(mark);
                }
                self.resync();
            }
            if self.lex.tok_pos == pos_before && self.lex.token != TType::Eof {
                self.advance();
            }
        }
    }

    fn record_alias(&mut self, alias: String, target: String, l: Line) {
        if let std::collections::hash_map::Entry::Vacant(e) =
            self.local_import_aliases.entry(alias.clone())
        {
            e.insert(target);
        } else {
            self.fail_at(l, format!("Duplicate import alias: {alias}"));
        }
    }

    pub fn parse_import_stmt(&mut self, line: Line) {
        if self.lex.token == TType::StrLit {
            let path = self.lex.attr.clone();
            self.advance();
            if self.lex.token == TType::As || self.is_contextual("as") {
                self.advance();
                let alias = self.expect_ident_context("import alias");
                if !alias.is_empty() {
                    self.record_alias(alias.clone(), alias, line);
                }
            } else {
                self.fail_at(
                    line,
                    "relative import requires 'as <alias>' to introduce a namespace",
                );
            }
            self.expect(TType::Semi);
            self.imports.push(Import {
                path,
                relative: true,
                source: String::new(),
                line,
                end: self.prev_loc(),
            });
        } else if self.lex.token == TType::Dot {
            self.advance();
            let mut parts = vec![self.expect_ident_context("import")];
            while self.lex.token == TType::Dot || self.lex.token == TType::ColonColon {
                self.advance();
                parts.push(self.expect_ident_context("import"));
            }
            if self.is_contextual("from") {
                self.fail("a sourced import names one package: import name from \"source\";");
                self.advance();
                if self.lex.token == TType::StrLit {
                    self.advance();
                }
            }
            if self.lex.token == TType::As || self.is_contextual("as") {
                self.advance();
                let alias = self.expect_ident_context("import alias");
                self.record_alias(alias, parts.join("::"), line);
            }
            self.expect(TType::Semi);
            self.imports.push(Import {
                path: parts.join("/"),
                relative: true,
                source: String::new(),
                line,
                end: self.prev_loc(),
            });
        } else if self.lex.token == TType::Ident {
            let first_loc = self.loc();
            let mut parts = vec![self.expect_ident_context("import")];
            let mut sub_imports = Vec::new();
            while self.lex.token == TType::Dot || self.lex.token == TType::ColonColon {
                self.advance();
                if self.lex.token == TType::LCurly {
                    self.advance();
                    while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
                        sub_imports.push(self.expect_ident_context("import"));
                        if self.lex.token == TType::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(TType::RCurly);
                    break;
                }
                parts.push(self.expect_ident_context("import"));
            }
            let mut source = String::new();
            if self.is_contextual("from") {
                if parts.len() > 1 {
                    self.fail_at(
                        first_loc,
                        "a sourced import names one package: import name from \"source\";",
                    );
                }
                self.advance();
                if self.lex.token != TType::StrLit {
                    self.fail_at(
                        self.loc(),
                        "expected the package's source, a string, after from",
                    );
                } else {
                    source = self.lex.attr.clone();
                    self.advance();
                }
            }
            if self.lex.token == TType::As || self.is_contextual("as") {
                self.advance();
                let alias = self.expect_ident_context("import alias");
                self.record_alias(alias, parts.join("::"), line);
            }
            self.expect(TType::Semi);
            let end = self.prev_loc();
            if sub_imports.is_empty() {
                self.imports.push(Import {
                    path: parts.join("/"),
                    relative: false,
                    source,
                    line,
                    end,
                });
            } else {
                let base = parts.join("/");
                for s in sub_imports {
                    self.imports.push(Import {
                        path: format!("{base}/{s}"),
                        relative: false,
                        source: source.clone(),
                        line,
                        end,
                    });
                }
            }
        } else {
            self.fail_at(
                line,
                "expected string literal or package name after 'import'",
            );
            self.resync();
            return;
        }

        if self.is_contextual("discharge") {
            self.advance();
            if self.is_contextual("requires") {
                self.advance();
            } else {
                self.fail("expected 'requires' after 'discharge'");
            }
            let _ = self.parse_expr();
            self.expect(TType::Semi);
        }
    }

    pub fn parse_top_decl(&mut self, is_local: bool) -> Option<NodeId> {
        self.current_ns = self.file_ns.clone();

        let is_pub = self.is_contextual("pub") && {
            let next_is_decl = matches!(
                self.lex.next,
                TType::Struct
                    | TType::Enum
                    | TType::Type
                    | TType::Const
                    | TType::Var
                    | TType::Let
                    | TType::Fn
                    | TType::Extern
                    | TType::Export
            ) || matches!(
                self.lex.nextattr.as_str(),
                "tracked"
                    | "effect"
                    | "handler"
                    | "verified"
                    | "property"
                    | "spec"
                    | "proof"
                    | "root"
            );
            if next_is_decl {
                self.advance();
                true
            } else {
                false
            }
        };

        let decl_line = self.loc();
        let is_tracked = self.is_contextual("tracked")
            && (self.lex.next == TType::Struct || self.lex.next == TType::Enum)
            && {
                self.advance();
                true
            };
        let is_root = self.is_contextual("root") && self.lex.next == TType::Struct && {
            self.advance();
            true
        };

        if self.lex.token == TType::Struct {
            return Some(self.parse_struct_decl(decl_line, is_root, is_tracked, is_pub, is_local));
        }
        if self.lex.token == TType::Enum {
            return Some(self.parse_enum_decl(is_tracked, is_pub, is_local));
        }
        if self.lex.token == TType::Type {
            return Some(self.parse_type_alias(is_pub, is_local));
        }
        if self.is_contextual("effect") && self.lex.next == TType::Ident {
            return Some(self.parse_effect_decl(is_pub, is_local));
        }
        if self.is_contextual("handler") && self.lex.next == TType::Ident {
            return Some(self.parse_handler_decl(is_pub, is_local, None));
        }
        if self.is_contextual("default") && self.is_next_contextual("handler") {
            self.advance();
            return Some(self.parse_handler_decl(is_pub, is_local, Some(decl_line)));
        }

        if matches!(self.lex.token, TType::Const | TType::Var | TType::Let) {
            let id = self.parse_var_decl(!is_local, is_pub);
            self.expect(TType::Semi);
            return Some(id);
        }

        if !is_local && self.lex.token == TType::Extern {
            let mut pre = ExternPrefix {
                line: self.loc(),
                doc: self.lex.leading_doc.clone(),
                cname: String::new(),
                dylib: String::new(),
            };
            self.advance();
            if self.lex.token == TType::StrLit {
                pre.cname = self.lex.attr.clone();
                self.advance();
            }
            if self.lex.token == TType::LCurly {
                let block = self.parse_extern_block(pre.cname);
                return block.into_iter().next();
            }
            return Some(self.parse_fn_decl(
                false,
                Some(pre),
                is_pub,
                FnRole::Normal,
                VerifiedMode::None,
            ));
        }

        let mut verified = VerifiedMode::None;
        if self.is_contextual("verified") {
            self.advance();
            let mut props = Vec::new();
            if self.lex.token == TType::LParen {
                self.advance();
                while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                    props.push(self.expect_ident());
                    if self.lex.token == TType::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(TType::RParen);
            }
            if !is_local && !is_pub && self.lex.token == TType::Semi {
                self.advance();
                for p in props {
                    if !self.file_verified.contains(&p) {
                        self.file_verified.push(p);
                    }
                }
                return Some(self.ast.new_node(NodeKind::NullLit, decl_line));
            }
            verified = VerifiedMode::Verified(props);
        }

        if self.is_contextual("proof") {
            return Some(self.parse_proof_decl(is_local, is_pub, verified));
        }

        let mut role = FnRole::Normal;
        if self.is_contextual("property") && self.is_next_contextual("spec") {
            self.advance();
            self.advance();
            role = FnRole::PropertySpec;
        } else if self.is_contextual("spec") {
            self.advance();
            role = FnRole::Spec;
        }

        let at_fn = matches!(self.lex.token, TType::Fn | TType::Export | TType::Extern)
            || role != FnRole::Normal
            || verified != VerifiedMode::None;

        if at_fn {
            return Some(self.parse_fn_decl(is_local, None, is_pub, role, verified));
        }

        self.fail(format!(
            "top-level declaration expected, found '{}'",
            self.tok_str()
        ));
        None
    }

    pub fn parse_struct_decl(
        &mut self,
        line: Line,
        is_root: bool,
        is_tracked: bool,
        _is_pub: bool,
        is_local: bool,
    ) -> NodeId {
        let first_type = self.ast.types.len();
        let doc = self.lex.leading_doc.clone();
        self.expect(TType::Struct);
        let name_loc = self.loc();
        let (ns, name) = self.parse_decl_name("struct declaration");
        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();

        let mut is_open = false;
        let mut fields = Vec::new();
        let mut invariants = Vec::new();
        let mut discharge_req = None;
        if self.lex.token == TType::Semi {
            self.advance();
            is_open = true;
        } else {
            self.expect(TType::LCurly);
            fields = self.parse_field_list("struct body");
            while self.is_contextual("invariant")
                || self.is_contextual("discharge")
                || self.lex.token == TType::DotDot
            {
                if self.is_contextual("invariant") {
                    self.advance();
                    invariants.push(self.parse_expr());
                    self.expect(TType::Semi);
                } else if self.is_contextual("discharge") {
                    self.advance();
                    if self.is_contextual("requires") {
                        self.advance();
                    } else {
                        self.fail("expected 'requires' after 'discharge'");
                    }
                    discharge_req = Some(self.parse_expr());
                    self.expect(TType::Semi);
                } else {
                    self.advance();
                    is_open = true;
                    if self.lex.token == TType::Comma {
                        self.advance();
                    }
                }
            }
            self.expect(TType::RCurly);
        }
        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let qname = Ast::qualified_name(&ns, &name);
        self.finish_struct_decl(
            SStruct {
                name,
                ns,
                qname,
                is_root,
                is_tracked,
                is_open,
                generics,
                fields,
                invariants,
                discharge_req,
                broken: false,
                unknown: false,
                insts: Vec::new(),
                line,
                end,
                doc,
            },
            name_loc,
            is_local,
        )
    }

    pub fn parse_enum_decl(&mut self, is_tracked: bool, _is_pub: bool, is_local: bool) -> NodeId {
        let first_type = self.ast.types.len();
        let line = self.loc();
        let doc = self.lex.leading_doc.clone();
        self.expect(TType::Enum);
        let name_loc = self.loc();
        let (ns, name) = self.parse_decl_name("enum declaration");
        self.check_not_redeclared(&ns, &name, "type", name_loc);
        let qname = Ast::qualified_name(&ns, &name);

        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();
        self.expect(TType::LCurly);
        let mut variants = Vec::new();
        let mut invariants = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            if self.is_contextual("invariant")
                && self.lex.next != TType::LCurly
                && self.lex.next != TType::Comma
            {
                break;
            }
            let vline = self.loc();
            let vdoc = self.lex.leading_doc.clone();
            let vname = self.expect_ident_context("enum variant");
            if variants.iter().any(|v: &SVariant| v.name == vname) {
                self.fail_at(vline, format!("duplicate variant name: {vname}"));
            }
            let mut has_payload = false;
            let mut fields = Vec::new();
            let mut discharge_req = None;
            if self.lex.token == TType::LCurly {
                self.advance();
                has_payload = true;
                fields = self.parse_field_list("variant body");
                if self.is_contextual("discharge") {
                    self.advance();
                    if self.is_contextual("requires") {
                        self.advance();
                    } else {
                        self.fail("expected 'requires' after 'discharge'");
                    }
                    discharge_req = Some(self.parse_expr());
                    self.expect(TType::Semi);
                }
                self.expect(TType::RCurly);
            }
            variants.push(SVariant {
                name: vname,
                has_payload,
                fields,
                discharge_req,
                line: vline,
                doc: vdoc,
            });
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
        }
        while self.is_contextual("invariant") {
            self.advance();
            invariants.push(self.parse_expr());
            self.expect(TType::Semi);
        }
        self.expect(TType::RCurly);
        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let enum_id = self.ast.enums.len();
        self.ast.enums.push(SEnum {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            is_tracked,
            generics,
            variants,
            invariants,
            broken: false,
            insts: Vec::new(),
            line,
            end,
            doc,
        });
        self.ast.ns_mut(&ns).enum_map.insert(name, enum_id);

        let node_id = self.ast.new_node(NodeKind::EnumDecl(enum_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }

    pub fn parse_type_alias(&mut self, _is_pub: bool, is_local: bool) -> NodeId {
        let line = self.loc();
        let doc = self.lex.leading_doc.clone();
        self.expect(TType::Type);
        let name_loc = self.loc();
        let (ns, name) = self.parse_decl_name("type alias");
        self.check_not_redeclared(&ns, &name, "type", name_loc);
        let qname = Ast::qualified_name(&ns, &name);
        self.expect(TType::Assign);
        let ty = self.parse_type(false);
        self.expect(TType::Semi);
        let end = self.prev_loc();

        let alias_id = self.ast.aliases.len();
        self.ast.aliases.push(SAlias {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            ty,
            line,
            end,
            doc,
        });
        self.ast.ns_mut(&ns).alias_map.insert(name, alias_id);

        let node_id = self.ast.new_node(NodeKind::AliasDecl(alias_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }

    pub fn parse_effect_decl(&mut self, is_pub: bool, is_local: bool) -> NodeId {
        let first_type = self.ast.types.len();
        let line = self.loc();
        self.advance();
        let (ns, name) = self.parse_decl_name("effect declaration");
        self.check_not_redeclared(&ns, &name, "effect", line);
        let qname = Ast::qualified_name(&ns, &name);

        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();

        self.expect(TType::LCurly);
        let mut members = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let mline = self.loc();
            self.expect(TType::Fn);
            let mname = self.expect_ident_context("effect operation");
            let mgenerics = self.parse_generic_params();
            let mparams = self.parse_params();
            let mut mrets = Vec::new();
            if self.lex.token == TType::Arrow {
                self.advance();
                loop {
                    mrets.push(self.parse_type(false));
                    if self.lex.token == TType::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            let mcontracts = self.parse_contracts();
            self.expect(TType::Semi);
            members.push(EffectMember {
                name: mname,
                generics: mgenerics,
                params: mparams,
                rets: mrets,
                contracts: mcontracts,
                line: mline,
            });
        }
        self.expect(TType::RCurly);
        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let eff_id = self.ast.effects.len();
        self.ast.effects.push(SEffect {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            is_pub,
            generics,
            members,
            broken: false,
            line,
            end,
        });
        self.ast.ns_mut(&ns).effect_map.insert(name, eff_id);

        let node_id = self.ast.new_node(NodeKind::EffectDecl(eff_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }

    pub fn parse_handler_decl(
        &mut self,
        is_pub: bool,
        is_local: bool,
        default_at: Option<Line>,
    ) -> NodeId {
        let first_type = self.ast.types.len();
        let line = default_at.unwrap_or_else(|| self.loc());
        self.advance();
        let (ns, name) = self.parse_decl_name("handler declaration");
        self.check_not_redeclared(&ns, &name, "handler", line);
        let qname = Ast::qualified_name(&ns, &name);

        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();

        let mut params = Vec::new();
        if self.lex.token == TType::LParen {
            params = self.parse_params();
        }
        if self.is_contextual("for") || self.lex.token == TType::For {
            self.advance();
        } else {
            self.fail("expected 'for' in handler declaration");
        }

        let (eff_ns, eff_name) = self.parse_qualified_name();
        let (eff_leaf, eff_qns, _) = crate::ast::split_name(&eff_name, &eff_ns);
        let effect_name = Ast::qualified_name(eff_qns, eff_leaf);
        let mut effect_args = Vec::new();
        if self.lex.token == TType::Lt {
            effect_args = self.parse_tyargs();
        }
        if self.lex.token == TType::Div {
            self.parse_effect_row();
        }

        self.expect(TType::LCurly);
        let mut members = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let mline = self.loc();
            let mname = if self.lex.token == TType::Return {
                self.advance();
                "return".to_string()
            } else if self.lex.token == TType::Fn {
                self.advance();
                self.expect_ident_context("handler operation")
            } else if self.lex.token == TType::Ident {
                self.expect_ident_context("handler operation")
            } else {
                self.fail("expected handler member ('return', 'fn op', or 'op')");
                self.advance();
                continue;
            };

            let mparams = self.parse_params();
            if self.lex.token == TType::Arrow {
                self.advance();
                self.parse_type(false);
            }
            let body = self.parse_block_expr();
            members.push(HandlerMember {
                name: mname,
                params: mparams,
                body,
                line: mline,
            });
        }
        self.expect(TType::RCurly);
        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let handler_id = self.ast.handlers.len();
        self.ast.handlers.push(SHandler {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            is_pub,
            generics,
            params,
            effect_name,
            effect_args,
            members,
            is_default: default_at.is_some(),
            broken: false,
            line,
            end,
        });
        self.ast.ns_mut(&ns).handler_map.insert(name, handler_id);

        let node_id = self.ast.new_node(NodeKind::HandlerDecl(handler_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }
}
