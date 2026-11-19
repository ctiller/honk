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

        let is_program = std::mem::take(&mut self.parsing_program);
        if !is_program {
            self.expect_context(TType::Fn, "function declaration");
        }

        let name_at = self.loc();
        let (ns, name) = if nested {
            let n = self.expect_ident_context("function declaration");
            if self.lex.token == TType::ColonColon {
                self.fail_at(
                    name_at,
                    "a nested function cannot be declared into a namespace",
                );
            }
            (self.current_ns.clone(), n)
        } else {
            self.parse_decl_name("function declaration")
        };
        let qname = Ast::qualified_name(&ns, &name);
        if !nested && !(is_program && name == "main" && ns.is_empty() && self.file_idx != 0) {
            let kind = if is_program { "program" } else { "function" };
            self.check_one_kind(&ns, &name, kind, name_at);
        }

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
                    self.fail_at(p_line, format!("parameter {p_name} has a default but no type: an untyped parameter takes its type from its argument (§7.1)"));
                }
                if is_program && !(name == "main" && ns.is_empty()) {
                    self.fail_at(p_line, format!("program parameter {p_name} has a default: program parameters have no defaults (§11.3)"));
                }
                default_val = Some(self.parse_expr());
            } else if params.last().is_some_and(|prev| prev.default_val.is_some()) {
                self.fail_at(p_line, format!("parameter {p_name} needs a default: only trailing parameters have defaults, and {} before it has one (§7.1)", params.last().unwrap().name));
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
            loop {
                rets.push(self.parse_type(false));
                if self.lex.token == TType::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            self.drop_unit_rets(&mut rets);
            has_rets = !rets.is_empty();
        }

        let mut has_effect_row = false;
        let mut effects = Vec::new();
        if self.lex.token == TType::Div {
            has_effect_row = true;
            effects = self.parse_effect_row();
            self.check_extern_row(is_extern, &effects, name_at, &name);
        }

        let stack_budget = self.parse_program_tail(is_program, has_effect_row);

        let saved_param_lt = std::mem::take(&mut self.cur_param_lifetimes);
        let saved_rels = std::mem::take(&mut self.pending_lifetime_rels);
        let saved_rel_nodes = std::mem::take(&mut self.lifetime_rel_nodes);
        for p in &params {
            if let Some(ty) = p.ty
                && let Some(lt) = self.ast.surface.type_lifetime.get(&ty)
            {
                self.cur_param_lifetimes
                    .push((lt.clone(), self.ast.types[ty].excl));
            }
        }
        let contracts = self.parse_contracts(false);
        // `programdecl := ... blockexpr` (§14): a program is never a demand.
        if is_program && self.lex.token != TType::LCurly {
            self.fail("a program needs a body (§14)");
        }
        let is_spec = role == FnRole::Spec || role == FnRole::PropertySpec;
        let is_property = role == FnRole::PropertySpec;
        let is_proof = role == FnRole::Proof;
        let mut verified_props = match verified {
            VerifiedMode::None => Vec::new(),
            VerifiedMode::Verified(v) => v,
        };
        for p in &self.file_verified {
            if !verified_props.contains(p) {
                verified_props.push(p.clone());
            }
        }

        let outer = self.cur_fn;
        // Total functions include abortfreedom (proofs §4.1).
        let is_checkfree = verified_props
            .iter()
            .any(|p| p == "abortfree" || p == "total")
            || (nested && outer.is_some_and(|o| self.ast.functions[o].checkfree));
        let fn_id = self.ast.functions.len();
        self.record_fn_lifetimes(fn_id);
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
            is_rec: false,
            nonrec_read: Default::default(),
            is_thread: false,
            is_spec,
            is_property,
            is_proof,
            is_demand: false,
            is_by_only: false,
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
            by_block: None,
            broken: false,
            broken_sig: false,
            handled_original: None,
            specs: Vec::new(),
            line,
            name_at,
            end: line,
            doc,
        });

        let mut body = None;
        let mut by_block = None;
        let mut is_demand = false;
        let mut is_by_only = false;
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
            self.advance();
            self.fail_at(
                self.loc(),
                "only an extern fn takes a symbol after its signature: = \"symbol\" (§7.10)",
            );
            if self.lex.token == TType::StrLit {
                self.advance();
            }
            self.expect(TType::Semi);
        } else if self.lex.token == TType::Semi {
            self.advance();
            is_demand = true;
        } else if !self.ast.functions[fn_id].contracts.is_empty()
            && self.lex.token != TType::LCurly
            && !(self.is_contextual("by") && self.lex.next == TType::LCurly)
        {
            is_demand = true;
        } else if self.is_contextual("by") && self.lex.next == TType::LCurly {
            self.advance();
            is_by_only = true;
            self.fn_depth += 1;
            let saved_fn = self.cur_fn.replace(fn_id);
            by_block = Some(self.parse_block_expr());
            self.cur_fn = saved_fn;
            self.fn_depth -= 1;
            if self.lex.token == TType::Semi {
                self.advance();
            }
        } else {
            if is_export && cname.is_empty() {
                cname = name.clone();
            }
            self.fn_depth += 1;
            let saved_fn = self.cur_fn.replace(fn_id);
            let b = self.parse_block_expr();
            if self.ast.functions[fn_id].rets.len() > 1 {
                self.forward_tail_call(b);
            }
            if self.is_contextual("by") && self.lex.next == TType::LCurly {
                self.advance();
                by_block = Some(self.parse_block_expr());
                if self.lex.token == TType::Semi {
                    self.advance();
                }
            }
            self.cur_fn = saved_fn;
            self.fn_depth -= 1;
            body = Some(b);
        }

        let end = self.prev_loc();
        self.cur_param_lifetimes = saved_param_lt;
        self.pending_lifetime_rels = saved_rels;
        self.lifetime_rel_nodes = saved_rel_nodes;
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
        sf.is_demand = is_demand;
        sf.is_by_only = is_by_only;
        sf.body = body;
        sf.by_block = by_block;
        sf.end = end;
        if is_program {
            self.ast.surface.programs.insert(fn_id, stack_budget);
            if name == "main" && ns.is_empty() {
                self.bind_main_args(fn_id);
            }
        }

        if !nested && !(name == "main" && ns.is_empty() && self.file_idx != 0) {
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
            effects = self.parse_row_braces();
        } else {
            let eline = self.loc();
            let (ns, name) = self.parse_qualified_name();
            // `::C` names the global namespace's C (language §11.1).
            let (ns, name) = match name.strip_prefix("::") {
                Some(g) => (String::new(), g.to_string()),
                None => (ns, name),
            };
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

    /// A function's contracts; `member` for a capability or handler
    /// member's. No `requires` or `ensures` takes a `by` (proofs §4.1).
    pub fn parse_contracts(&mut self, member: bool) -> Vec<Contract> {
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
            let expr = {
                let prev = self.in_requires_contract;
                self.in_requires_contract = kind == ContractKind::Requires;
                let (mark, nodes_mark) = (
                    self.pending_lifetime_rels.len(),
                    self.lifetime_rel_nodes.len(),
                );
                let e = self.parse_expr_no_struct_lit();
                if self.in_requires_contract {
                    self.keep_conjunct_lifetime_rels(e, mark, nodes_mark);
                }
                self.in_requires_contract = prev;
                e
            };
            if let NodeKind::ProofBy { .. } = self.ast.nodes[expr].kind {
                let at = self.ast.nodes[expr].line;
                if kind == ContractKind::Requires {
                    self.fail_at(
                        at,
                        "a requires takes no by: its evidence is written at each call",
                    );
                } else if kind == ContractKind::Ensures && member {
                    self.fail_at(
                        at,
                        "a member's ensures takes no by: each resume discharges it",
                    );
                } else if kind == ContractKind::Ensures {
                    self.fail_at(
                        at,
                        "an ensures takes no by: the function's trailing by block is its evidence",
                    );
                }
            }
            if self.lex.token == TType::Semi {
                self.advance();
            }
            contracts.push(Contract { kind, expr, line });
        }
        contracts
    }

    /// `<T>`, `<'a>`, `<T, 'a>` or `<'a, T>` before a declared name
    /// (language §4.4): the type name it binds, if any. A lifetime label
    /// binds nothing a type can name here.
    fn parse_declcap(&mut self) -> Option<String> {
        self.advance();
        let mut ty = None;
        for _ in 0..2 {
            if self.lex.token == TType::Lifetime {
                self.advance();
            } else if self.lex.token == TType::Ident && ty.is_none() {
                ty = Some(self.expect_ident_context("declaration capture"));
            } else {
                self.fail(format!(
                    "a type or lifetime name expected in a declaration capture, found '{}'",
                    self.tok_str()
                ));
                break;
            }
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_context(TType::Gt, "declaration capture");
        ty
    }

    /// `let p = e;` with `p` a destructuring pattern (language §4.4): the
    /// first declaration, the rest left for the block.
    fn parse_destructure_decl(&mut self, is_var: bool, line: Line) -> NodeId {
        let p = self.parse_destructure();
        self.expect_context(TType::Assign, "destructuring declaration");
        let init = self.parse_expr();
        let mut stmts = self.destructure_decl(&p, init, is_var, line);
        if stmts.is_empty() {
            let b = self.ast.new_node(
                NodeKind::Block {
                    stmts: Vec::new(),
                    tail: None,
                    broken_at: -1,
                },
                line,
            );
            return self.ast.finish(b, self.prev_loc());
        }
        let first = stmts.remove(0);
        self.extra_stmts.extend(stmts);
        first
    }

    pub fn parse_var_decl(&mut self, is_global: bool, is_pub: bool) -> NodeId {
        let line = self.loc();
        let doc = self.lex.leading_doc.clone();
        let mut is_var = false;
        if self.lex.token == TType::Var {
            if is_global {
                self.check_global_var();
            }
            is_var = true;
            self.advance();
        } else if self.lex.token == TType::Let {
            self.advance();
        } else if is_global && self.is_contextual("atomic") {
            // honk0 keeps an atomic as a variable its methods rewrite to.
            is_var = true;
            self.advance();
            self.parsing_atomic = true;
        } else {
            self.fail("let or var expected");
        }

        if !is_global && self.starts_destructure() {
            return self.parse_destructure_decl(is_var, line);
        }
        let mut names = Vec::new();
        let mut names_at = Vec::new();
        let mut caps: Vec<(usize, String)> = Vec::new();
        let mut ns = self.current_ns.clone();
        loop {
            if !is_global
                && self.lex.token == TType::Lt
                && let Some(t) = self.parse_declcap()
            {
                caps.push((names.len(), t));
            }
            names_at.push(self.loc());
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

        let atomic = std::mem::take(&mut self.parsing_atomic);
        if atomic {
            for n in &names {
                self.ast.surface.atomics.insert(Ast::qualified_name(&ns, n));
            }
        }
        let mut type_at = None;
        let ty = if self.lex.token == TType::Colon {
            self.advance();
            type_at = Some(self.loc());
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
                self.fail("let global declarations require an initializer");
            }
            // Every global has one, an atomic included (§11.1).
            if inits.is_empty() && atomic {
                self.fail("atomic global declarations require an initializer (§11.1)");
            }
            if names.len() != 1 {
                let at = names_at.get(1).copied().unwrap_or(line);
                self.fail_at(at, "global declarations declare a single name");
            }
            if let Some(first_name) = names.first() {
                self.check_not_redeclared(&ns, first_name, "global", line);
            }
        }

        let node_id = self.ast.new_node(
            NodeKind::VarDecl {
                is_var,
                is_const: false,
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
        self.ast.surface.decl_names_at.insert(node_id, names_at);
        if !caps.is_empty() {
            self.ast.surface.decl_type_caps.insert(line, caps);
        }
        if let Some(l) = type_at {
            self.ast.surface.decl_type_at.insert(line, l);
        }

        if is_global {
            let first = names.into_iter().next();
            first.map(|n| self.ast.ns_mut(&ns).global_map.insert(n, node_id));
            self.note_global_init(node_id);
            self.ast.globals.push(node_id);
            self.ast.topdecls.push(node_id);
        }
        node_id
    }

    /// A tail call in the body of a function with several results forwards
    /// them all, as `return f()` does (§7.1).
    fn forward_tail_call(&mut self, b: NodeId) {
        let NodeKind::Block { tail: Some(t), .. } = self.ast.nodes[b].kind else {
            return;
        };
        if !matches!(self.ast.nodes[t].kind, NodeKind::Call { .. }) {
            return;
        }
        let line = self.ast.nodes[t].line;
        let r = self.ast.new_node(
            NodeKind::Return {
                vals: vec![t],
                from: String::new(),
                ns: crate::parser::capability::TAIL_FORWARD.to_string(),
            },
            line,
        );
        let r = self.ast.finish(r, self.prev_loc());
        if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[b].kind {
            stmts.push(r);
            *tail = None;
        }
    }
}
