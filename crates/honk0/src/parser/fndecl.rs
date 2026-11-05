use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::token::TType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FnRole {
    #[default]
    Normal,
    Spec,
    Proof,
    PropertySpec,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum VerifiedMode {
    #[default]
    None,
    Verified(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct ExternPrefix {
    pub line: Line,
    pub doc: String,
    pub cname: String,
    pub dylib: String,
}

impl<'a, 'b> Parser<'a, 'b> {
    pub fn parse_extern_block(&mut self, lib: String) -> Vec<NodeId> {
        if lib.is_empty() {
            self.fail("an extern block names the library it binds from: extern \"lib\" {");
        }
        self.expect_context(TType::LCurly, "extern block");
        let mut decls = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let pos_before = self.lex.tok_pos;
            let diag_before = self.ast.diagnostics.len();
            let pre = ExternPrefix {
                line: self.loc(),
                doc: self.lex.leading_doc.clone(),
                cname: String::new(),
                dylib: lib.clone(),
            };
            let node_id =
                self.parse_fn_decl(false, Some(pre), false, FnRole::Normal, VerifiedMode::None);
            decls.push(node_id);
            if self.ast.diagnostics.len() > diag_before {
                self.resync();
            }
            if self.lex.tok_pos == pos_before
                && self.lex.token != TType::RCurly
                && self.lex.token != TType::Eof
            {
                self.advance();
            }
        }
        self.expect_context(TType::RCurly, "extern block");
        decls
    }

    pub fn parse_fn_decl(
        &mut self,
        nested: bool,
        pre: Option<ExternPrefix>,
        is_pub: bool,
        role: FnRole,
        verified: VerifiedMode,
    ) -> NodeId {
        let line = if let Some(ref p) = pre {
            p.line
        } else {
            self.loc()
        };
        let doc = if let Some(ref p) = pre {
            p.doc.clone()
        } else {
            self.lex.leading_doc.clone()
        };
        let in_block = pre.as_ref().is_some_and(|p| !p.dylib.is_empty());
        let mut is_extern = pre.is_some();
        let mut cname = pre.as_ref().map_or_else(String::new, |p| p.cname.clone());
        let dylib = pre.as_ref().map_or_else(String::new, |p| p.dylib.clone());
        let mut oldcname = !in_block && !cname.is_empty();

        if in_block && self.lex.token == TType::StrLit {
            self.fail(format!(
                "a member's symbol follows its signature: fn name(...) = \"{}\"; (§7.10)",
                self.lex.attr
            ));
            self.advance();
        }

        let mut is_checkfree = false;
        if self.is_contextual("checkfree") {
            is_checkfree = true;
            self.advance();
        }

        let mut is_export = false;
        if self.lex.token == TType::Export {
            if is_extern {
                self.fail("export fn cannot be extern");
            }
            is_export = true;
            if nested {
                self.fail("export fn must be declared at top level");
            }
            self.advance();
            if self.lex.token == TType::StrLit {
                cname = self.lex.attr.clone();
                self.advance();
            }
        }

        if self.lex.token == TType::Extern {
            if is_export {
                self.fail("export fn cannot be extern");
            }
            if in_block {
                self.fail("a declaration in an extern block is written without extern: the block's extern covers it");
            }
            if is_extern {
                self.fail("extern repeated in a function declaration");
            }
            is_extern = true;
            if nested {
                self.fail("extern fn must be declared at top level");
            }
            self.advance();
            if self.lex.token == TType::StrLit {
                cname = self.lex.attr.clone();
                oldcname = true;
                self.advance();
            }
        }

        if !is_checkfree && self.is_contextual("checkfree") {
            is_checkfree = true;
            self.advance();
        }
        if is_checkfree && is_extern {
            self.fail("extern fn cannot be checkfree: it has no body to check");
        }

        let mut is_simd = false;
        if self.lex.token == TType::Simd {
            self.advance();
            if is_extern {
                self.fail("extern fn cannot be simd: it has no body to compile");
            }
            is_simd = true;
        }

        let mut is_inline = false;
        if self.is_contextual("inline") {
            if is_extern {
                self.fail("extern fn cannot be inline: it has no body to copy");
            }
            if is_export {
                self.fail("export fn cannot be inline: its C wrapper calls it");
            }
            if is_simd {
                self.fail("simd fn cannot be inline: its callers would run the baseline only");
            }
            self.advance();
            is_inline = true;
        }

        let mut is_recursive = false;
        if self.lex.token == TType::Recursive {
            self.advance();
            is_recursive = true;
            if is_inline && is_recursive {
                self.fail("recursive fn cannot be inline");
            }
        }

        let mut is_thread_fn = false;
        if self.lex.token == TType::ThreadFn {
            if is_inline {
                self.fail("thread_fn cannot be inline");
            }
            if is_export || is_simd || is_recursive {
                self.fail("thread_fn cannot have modifiers");
            }
            if nested {
                self.fail("thread_fn must be declared at top level");
            }
            is_thread_fn = true;
            self.advance();
        } else {
            self.expect_context(TType::Fn, "function declaration");
        }

        let (ns, name) = if nested {
            let n = self.expect_ident_context("function declaration");
            if self.lex.token == TType::ColonColon {
                self.fail("a nested function cannot be declared into a namespace");
            }
            (self.current_ns.clone(), n)
        } else {
            self.parse_decl_name("function declaration")
        };
        let qname = Ast::qualified_name(&ns, &name);

        let first_type = self.ast.types.len();
        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();

        self.expect_context(TType::LParen, "function declaration");
        let mut params = Vec::new();
        while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
            let mut is_var = false;
            let mut is_tracked = false;
            loop {
                if self.lex.token == TType::Var && !is_var {
                    self.advance();
                    is_var = true;
                } else if self.is_contextual("tracked") && !is_tracked {
                    self.advance();
                    is_tracked = true;
                } else {
                    break;
                }
            }
            let p_line = self.loc();
            let p_name = self.expect_ident_context("parameter list");
            if params.iter().any(|p: &Param| p.name == p_name) {
                self.fail(format!("duplicate parameter name: {p_name}"));
            }
            let ty = if self.lex.token == TType::Colon {
                self.advance();
                Some(self.parse_type(false))
            } else {
                None
            };
            let mut default_val = None;
            if self.lex.token == TType::Assign {
                self.advance();
                if ty.is_none() {
                    self.fail(format!("parameter {p_name} has a default but no type: an untyped parameter takes its type from its argument (§7.1)"));
                }
                if is_thread_fn {
                    self.fail(format!("thread_fn parameter {p_name} cannot have a default: thread_spawn passes every argument (§11.2)"));
                }
                default_val = Some(self.parse_expr());
            } else if params.last().is_some_and(|prev| prev.default_val.is_some()) {
                self.fail(format!("parameter {p_name} needs a default: only trailing parameters have defaults, and {} before it has one (§7.1)", params.last().unwrap().name));
            }
            params.push(Param {
                name: p_name,
                ty,
                default_val,
                is_var,
                is_tracked,
                line: p_line,
            });
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        self.expect_context(TType::RParen, "function declaration");

        let mut has_rets = false;
        let mut rets = Vec::new();
        if self.lex.token == TType::Arrow {
            self.advance();
            has_rets = true;
            loop {
                rets.push(self.parse_type(false));
                if self.lex.token == TType::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        let mut has_effect_row = false;
        let mut effects = Vec::new();
        if self.lex.token == TType::Div {
            has_effect_row = true;
            effects = self.parse_effect_row();
        }

        let contracts = self.parse_contracts();
        let is_spec = role == FnRole::Spec || role == FnRole::PropertySpec;
        let is_property = role == FnRole::PropertySpec;
        let is_proof = role == FnRole::Proof;
        let verified_props = match verified {
            VerifiedMode::None => Vec::new(),
            VerifiedMode::Verified(v) => v,
        };

        let outer = self.cur_fn;
        let is_checkfree =
            is_checkfree || (nested && outer.is_some_and(|o| self.ast.functions[o].checkfree));
        let fn_id = self.ast.functions.len();
        self.ast.functions.push(SFunction {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            cname: String::new(),
            dylib,
            is_pub,
            is_nested: nested,
            is_extern,
            is_export,
            is_simd,
            is_inline,
            is_rec: is_recursive,
            is_thread: is_thread_fn,
            is_spec,
            is_property,
            is_proof,
            checkfree: is_checkfree,
            reads_all_tops: false,
            takes_loc: false,
            verified_props,
            outer,
            generics: generics.clone(),
            params,
            has_rets,
            rets,
            has_effect_row,
            effects,
            contracts,
            body: None,
            broken: false,
            broken_sig: false,
            specs: Vec::new(),
            line,
            end: line,
            doc,
        });

        let mut body = None;
        if is_extern {
            if self.lex.token == TType::Assign {
                self.advance();
                if self.lex.token != TType::StrLit {
                    self.fail(
                        "an extern fn's symbol is a string: fn name(...) = \"symbol\"; (§7.10)",
                    );
                } else {
                    if oldcname {
                        self.fail(format!("extern fn {name} names its symbol twice, as \"{cname}\" and \"{}\": write only = \"{}\"", self.lex.attr, self.lex.attr));
                    }
                    cname = self.lex.attr.clone();
                    self.advance();
                }
            }
            if cname.is_empty() {
                cname = name.clone();
            }
            self.expect_context(TType::Semi, "extern declaration");
        } else if self.lex.token == TType::Assign {
            self.fail_at(
                self.loc(),
                "only an extern fn takes a symbol after its signature: = \"symbol\" (§7.10)",
            );
            self.expect(TType::Semi);
        } else if self.lex.token == TType::Semi {
            self.fail_at(line, "function declared without body or 'extern'");
            self.advance();
        } else {
            if is_export && cname.is_empty() {
                cname = name.clone();
            }
            self.fn_depth += 1;
            let saved_fn = self.cur_fn.replace(fn_id);
            let b = self.parse_block_expr();
            self.cur_fn = saved_fn;
            self.fn_depth -= 1;
            body = Some(b);
        }

        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let sf = &mut self.ast.functions[fn_id];
        sf.reads_all_tops = is_extern && cname == "gs_trim_memory";
        sf.takes_loc = is_extern
            && matches!(
                cname.as_str(),
                "gs_slice_pool_place" | "gs_slice_pool_free" | "gs_slice_pool_regrow"
            );
        sf.cname = cname;
        sf.body = body;
        sf.end = end;

        if !nested && !(name == "main" && self.file_idx != 0) {
            self.ast
                .ns_mut(&ns)
                .function_map
                .entry(name)
                .or_default()
                .push(fn_id);
        }

        let node_id = self.ast.new_node(NodeKind::FnDecl(fn_id), line);
        self.ast.finish(node_id, end);
        if !nested {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }

    pub fn parse_effect_row(&mut self) -> Vec<EffectRef> {
        if self.lex.token != TType::Div {
            return Vec::new();
        }
        self.advance();
        let mut effects = Vec::new();
        if self.lex.token == TType::LCurly {
            self.advance();
            while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
                let eline = self.loc();
                let (ns, name) = self.parse_qualified_name();
                let mut args = Vec::new();
                if self.lex.token == TType::Lt {
                    args = self.parse_tyargs();
                }
                effects.push(EffectRef {
                    name,
                    ns,
                    args,
                    line: eline,
                });
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect(TType::RCurly);
        } else {
            let eline = self.loc();
            let (ns, name) = self.parse_qualified_name();
            let mut args = Vec::new();
            if self.lex.token == TType::Lt {
                args = self.parse_tyargs();
            }
            effects.push(EffectRef {
                name,
                ns,
                args,
                line: eline,
            });
        }
        effects
    }

    pub fn parse_contracts(&mut self) -> Vec<Contract> {
        let mut contracts = Vec::new();
        while self.is_contextual("requires")
            || self.is_contextual("ensures")
            || self.is_contextual("decreases")
        {
            let line = self.loc();
            let kind = if self.is_contextual("requires") {
                self.advance();
                ContractKind::Requires
            } else if self.is_contextual("ensures") {
                self.advance();
                ContractKind::Ensures
            } else {
                self.advance();
                ContractKind::Decreases
            };
            if kind == ContractKind::Ensures && self.lex.token == TType::BitOr {
                self.advance();
                let _ = self.expect_ident();
                if self.lex.token == TType::Colon {
                    self.advance();
                    self.parse_type(false);
                }
                self.expect(TType::BitOr);
            }
            let expr = self.parse_expr_no_struct_lit();
            if self.lex.token == TType::Semi {
                self.advance();
            }
            contracts.push(Contract { kind, expr, line });
        }
        contracts
    }

    pub fn parse_var_decl(&mut self, is_global: bool, is_pub: bool) -> NodeId {
        let line = self.loc();
        let doc = self.lex.leading_doc.clone();
        let mut is_var = false;
        let mut is_const = false;
        if self.lex.token == TType::Var {
            is_var = true;
            self.advance();
        } else if self.lex.token == TType::Let {
            self.advance();
        } else if self.lex.token == TType::Const {
            is_const = true;
            self.advance();
        } else {
            self.fail("let, var or const expected");
        }

        let mut names = Vec::new();
        let mut ns = self.current_ns.clone();
        loop {
            if is_global {
                let (decl_ns, name) = self.parse_decl_name("global declaration");
                ns = decl_ns;
                names.push(name);
            } else {
                names.push(self.expect_ident_context("variable declaration"));
            }
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
        }

        let ty = if self.lex.token == TType::Colon {
            self.advance();
            Some(self.parse_type(false))
        } else {
            None
        };
        let mut by_ref = false;
        if self.lex.token == TType::DotAssign {
            by_ref = true;
            self.advance();
        }

        let mut inits = Vec::new();
        if by_ref || self.lex.token == TType::Assign {
            if !by_ref {
                self.advance();
            }
            loop {
                inits.push(self.parse_expr());
                if self.lex.token == TType::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if is_global {
            if inits.is_empty() && !is_var {
                self.fail("let and const global declarations require an initializer");
            }
            if names.len() != 1 {
                self.fail("global declarations declare a single name");
            }
            if let Some(first_name) = names.first() {
                self.check_not_redeclared(&ns, first_name, "global", line);
            }
        }

        let node_id = self.ast.new_node(
            NodeKind::VarDecl {
                is_var,
                is_const,
                is_global,
                is_pub,
                by_ref,
                results: false,
                names: names.clone(),
                ns: ns.clone(),
                ty,
                inits,
                doc,
            },
            line,
        );
        let end = self.prev_loc();
        self.ast.finish(node_id, end);

        if is_global && let Some(first_name) = names.into_iter().next() {
            self.ast.ns_mut(&ns).global_map.insert(first_name, node_id);
            self.ast.globals.push(node_id);
        }
        node_id
    }
}
