//! Capabilities, handler members, and control-body exits (effects §3.1,
//! §3.6, §3.7; grammar §14). A capability is honk0's `SEffect`; members
//! with bodies become its default handler.

use super::Parser;
use crate::ast::*;
use crate::diag::Line;
use crate::token::TType;

/// The marker a `resume`, `unwind`, or `become` exit carries in its
/// `Return { from }` until handler lowering rewrites it.
pub const EXIT_RESUME: &str = "#resume";
pub const EXIT_UNWIND: &str = "#unwind";
pub const EXIT_BECOME: &str = "#become";
/// The `ns` of the `return` a forwarding tail call becomes (§7.1).
pub const TAIL_FORWARD: &str = "#tail";

/// The unit type `()` is the prelude's empty struct `platform::Unit`.
pub const UNIT_NS: &str = "platform";
pub const UNIT_NAME: &str = "Unit";

impl<'a, 'b> Parser<'a, 'b> {
    pub fn unit_type(&mut self, line: Line) -> TypeId {
        self.ast.new_type(
            TypeKind::Unresolved {
                name: UNIT_NAME.into(),
                ns: UNIT_NS.into(),
                args: Vec::new(),
                varmode: false,
                expansion_binding: 0,
                expansion_error: String::new(),
            },
            line,
        )
    }

    pub fn is_unit_type(&self, t: TypeId) -> bool {
        matches!(&self.ast.types[t].kind, TypeKind::Unresolved { name, ns, args, .. }
            if name == UNIT_NAME && ns == UNIT_NS && args.is_empty())
    }

    /// `()` as an expression: the unit value.
    pub fn unit_value(&mut self, line: Line) -> NodeId {
        let ty = self.unit_type(line);
        let id = self.ast.new_node(
            NodeKind::StructLit {
                ty,
                inits: Vec::new(),
                default_all: false,
            },
            line,
        );
        self.ast.finish(id, line)
    }

    /// A result list of just `()` declares no results.
    pub fn drop_unit_rets(&self, rets: &mut Vec<TypeId>) {
        if rets.len() == 1 && self.is_unit_type(rets[0]) {
            rets.clear();
        }
    }

    fn parse_rets(&mut self) -> Vec<TypeId> {
        let mut rets = Vec::new();
        if self.lex.token == TType::Arrow {
            self.advance();
            loop {
                rets.push(self.parse_type(false));
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.drop_unit_rets(&mut rets);
        rets
    }

    /// `excl` or `excl(p, ...)` after a member's signature.
    fn parse_excl_clause(&mut self) -> Option<Vec<String>> {
        if !self.is_contextual("excl") {
            return None;
        }
        self.advance();
        let mut pools = Vec::new();
        if self.lex.token == TType::LParen {
            self.advance();
            while self.lex.token == TType::Ident {
                pools.push(self.expect_ident());
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect(TType::RParen);
        }
        Some(pools)
    }

    /// `fn` or `effect` at a member; false (and an error) otherwise.
    fn member_kind(&mut self, what: &str) -> Option<bool> {
        if self.lex.token == TType::Fn {
            self.advance();
            Some(false)
        } else if self.is_contextual("effect") && self.lex.next == TType::Ident {
            self.advance();
            Some(true)
        } else {
            self.fail(format!(
                "expected {what} member ('fn' or 'effect'), found '{}'",
                self.tok_str()
            ));
            self.advance();
            None
        }
    }

    /// `[pub] capability Name<..> { members }` or `capability G = { row };`.
    pub fn parse_capability_decl(&mut self, is_pub: bool, is_local: bool) -> NodeId {
        let first_type = self.ast.types.len();
        let line = self.loc();
        self.advance();
        let (ns, name) = self.parse_decl_name("capability declaration");
        let qname = Ast::qualified_name(&ns, &name);
        if self.lex.token == TType::Assign {
            self.check_one_kind(&ns, &name, "capability", line);
            self.advance();
            let row = self.parse_row_braces();
            self.expect(TType::Semi);
            self.ast.surface.groups.insert(qname, row);
            let id = self.ast.new_node(NodeKind::NullLit, line);
            return self.ast.finish(id, self.prev_loc());
        }
        self.check_not_redeclared(&ns, &name, "capability", line);
        let saved = self.current_generics.len();
        let generics = self.parse_generic_params();
        self.expect(TType::LCurly);
        let mut members = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let mline = self.loc();
            // `verified(abortfree) fn m(...)` (effects §3.1, proofs §4.1).
            let mut checkfree = false;
            if self.is_contextual("verified") {
                self.advance();
                if self.lex.token == TType::LParen {
                    self.advance();
                    while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
                        checkfree |= self.expect_ident() == "abortfree";
                        if self.lex.token != TType::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect(TType::RParen);
                }
            }
            let Some(is_effect) = self.member_kind("capability") else {
                continue;
            };
            let mname_at = self.loc();
            let mname = self.expect_ident_context("capability member");
            // Only `fn` members overload one another (language §11.1).
            if members
                .iter()
                .any(|m: &EffectMember| m.name == mname && (m.is_effect || is_effect))
            {
                self.fail_at(mname_at, format!("member already declared: {mname}"));
            }
            let mgenerics = self.parse_generic_params();
            let mparams = self.parse_params();
            let mrets = self.parse_rets();
            let excl = self.parse_excl_clause();
            let mcontracts = self.parse_contracts(true);
            let default = if self.lex.token == TType::LCurly {
                let saved_by = std::mem::replace(&mut self.in_by, false);
                let b = self.parse_block_expr();
                self.in_by = saved_by;
                Some(b)
            } else {
                // A contract's own `;` may end the member.
                if mcontracts.is_empty() || self.lex.token == TType::Semi {
                    self.expect(TType::Semi);
                }
                None
            };
            members.push(EffectMember {
                name: mname,
                generics: mgenerics,
                params: mparams,
                rets: mrets,
                contracts: mcontracts,
                line: mline,
                is_effect,
                excl,
                default,
                checkfree,
                never_resumes: false,
            });
        }
        self.expect(TType::RCurly);
        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let defaults: Vec<HandlerMember> = members
            .iter()
            .filter_map(|m| {
                Some(HandlerMember {
                    name: m.name.clone(),
                    params: m.params.clone(),
                    body: m.default?,
                    line: m.line,
                    is_effect: m.is_effect,
                })
            })
            .collect();
        let eff_id = self.ast.effects.len();
        self.ast.effects.push(SEffect {
            name: name.clone(),
            ns: ns.clone(),
            qname: qname.clone(),
            is_pub,
            generics: generics.clone(),
            members,
            broken: false,
            line,
            end,
        });
        self.ast.ns_mut(&ns).effect_map.insert(name.clone(), eff_id);
        let node_id = self.ast.new_node(NodeKind::EffectDecl(eff_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        if !defaults.is_empty() {
            let hname = format!("__default_{}", qname.replace("::", "_"));
            let handler_id = self.ast.handlers.len();
            self.ast.handlers.push(SHandler {
                name: hname.clone(),
                ns: ns.clone(),
                qname: Ast::qualified_name(&ns, &hname),
                is_pub,
                generics,
                params: Vec::new(),
                effect_name: qname,
                effect_args: Vec::new(),
                members: defaults,
                is_default: true,
                broken: false,
                line,
                end,
                name_at: line,
                effect_at: line,
            });
            self.ast.ns_mut(&ns).handler_map.insert(hname, handler_id);
            let hn = self.ast.new_node(NodeKind::HandlerDecl(handler_id), line);
            self.ast.finish(hn, end);
            if !is_local {
                self.ast.topdecls.push(hn);
            }
        }
        node_id
    }

    /// `{ A, excl B<T>, ... }` (rows and groups).
    pub fn parse_row_braces(&mut self) -> Vec<EffectRef> {
        let mut effects = Vec::new();
        self.expect(TType::LCurly);
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            let _ = self.parse_excl_clause();
            let eline = self.loc();
            let (ns, name) = self.parse_qualified_name();
            // `::C` names the global namespace's C (language §11.1).
            let (ns, name) = match name.strip_prefix("::") {
                Some(g) => (String::new(), g.to_string()),
                None => (ns, name),
            };
            let args = self.parse_tyargs();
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
        effects
    }

    /// One handler member: `(fn|effect) name<..>(params) (-> rets)? contracts block`.
    pub fn parse_handler_member(&mut self) -> Option<HandlerMember> {
        let line = self.loc();
        let is_effect = self.member_kind("handler")?;
        let name = self.expect_ident_context("handler member");
        let _ = self.parse_generic_params();
        let params = self.parse_params();
        let _ = self.parse_rets();
        let _ = self.parse_contracts(true);
        let saved_by = std::mem::replace(&mut self.in_by, false);
        let body = self.parse_block_expr();
        self.in_by = saved_by;
        if !is_effect {
            self.no_exits(body);
        }
        Some(HandlerMember {
            name,
            params,
            body,
            line,
            is_effect,
        })
    }

    /// `resume e?`, `unwind e?`, `become call` (effects §3.1), as a marked
    /// `Return` the handler lowering rewrites.
    pub fn parse_exit(&mut self, line: Line) -> Option<NodeId> {
        let from = if self.is_contextual("resume") {
            EXIT_RESUME
        } else if self.is_contextual("unwind") {
            EXIT_UNWIND
        } else if self.is_contextual("become") {
            EXIT_BECOME
        } else {
            return None;
        };
        self.advance();
        let saved = (self.stmt_level, self.stmt_ended);
        (self.stmt_level, self.stmt_ended) = (false, false);
        let mut vals = Vec::new();
        if !matches!(
            self.lex.token,
            TType::Semi | TType::RCurly | TType::Comma | TType::RParen
        ) {
            let v = self.parse_expr();
            if from == EXIT_BECOME && !matches!(self.ast.nodes[v].kind, NodeKind::Call { .. }) {
                self.fail_at(line, "become's operand is a call (§7.12)");
            }
            vals.push(v);
        } else if from == EXIT_BECOME {
            self.fail_at(line, "become's operand is a call (§7.12)");
        }
        (self.stmt_level, self.stmt_ended) = saved;
        let r = self.ast.new_node(
            NodeKind::Return {
                vals,
                from: from.to_string(),
                ns: String::new(),
            },
            line,
        );
        Some(self.ast.finish(r, self.prev_loc()))
    }

    /// `resume` and `unwind` belong to an `effect` member's control body
    /// (effects §3.1); a `fn` member's body has neither.
    pub fn no_exits(&mut self, n: NodeId) {
        if let NodeKind::Return { from, .. } = &self.ast.nodes[n].kind
            && (from == EXIT_RESUME || from == EXIT_UNWIND)
        {
            let what = &from[1..];
            let msg = format!("{what} is only valid in an effect member's body");
            let at = self.ast.nodes[n].line;
            self.fail_at(at, msg);
            return;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::FnDecl(_)) {
            return;
        }
        let mut kids = Vec::new();
        crate::clone::children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.no_exits(c);
        }
    }

    /// A global is a constant or an atomic (§11.1); the stdlib keeps
    /// honk0's own state in variables.
    pub fn check_global_var(&mut self) {
        let stdlib = self.ast.stdlib_file(self.file_idx)
            || self
                .ast
                .sources
                .get(self.file_idx)
                .is_some_and(|(p, _)| p.replace('\\', "/").contains("stdlib/"));
        if !stdlib {
            self.fail("a global is a constant or an atomic (§11.1)");
        }
    }

    /// After a program's signature (language §11.3): its required row, and
    /// `stack(n)`.
    pub fn parse_program_tail(&mut self, is_program: bool, has_row: bool) -> Option<NodeId> {
        if !is_program {
            return None;
        }
        if !has_row {
            self.fail("a program writes its effect row after `/` (§11.3)");
        }
        if !(self.is_contextual("stack") && self.lex.next == TType::LParen) {
            return None;
        }
        self.advance();
        self.advance();
        let n = self.parse_expr();
        self.expect_context(TType::RParen, "program stack budget");
        Some(n)
    }

    /// An `extern fn` writes no row or the empty one (effects §3.5).
    pub fn check_extern_row(&mut self, is_extern: bool, row: &[EffectRef], at: Line, name: &str) {
        if is_extern && !row.is_empty() {
            self.fail_at(at, format!("extern fn {name} may write only the empty row"));
        }
    }

    /// Where a global's initializer starts, and whether evaluating it may
    /// fail, as written: compile-time evaluation reports there (language
    /// §11.1). Literals, names, field reads and aggregates of them cannot
    /// fail; an operator, index, cast or call may (§6.2, §9.3).
    pub fn note_global_init(&mut self, g: NodeId) {
        let NodeKind::VarDecl { inits, .. } = &self.ast.nodes[g].kind else {
            return;
        };
        let inits = inits.clone();
        fn start(ast: &Ast, n: NodeId) -> Line {
            match &ast.nodes[n].kind {
                NodeKind::Binary { lhs, .. } => start(ast, *lhs),
                NodeKind::ProofBy { expr, .. } => start(ast, *expr),
                _ => ast.nodes[n].line,
            }
        }
        fn may_fail(ast: &Ast, n: NodeId) -> bool {
            let mut found = !matches!(
                ast.nodes[n].kind,
                NodeKind::IntLit { .. }
                    | NodeKind::FltLit { .. }
                    | NodeKind::StrLit { .. }
                    | NodeKind::BoolLit(_)
                    | NodeKind::NullLit
                    | NodeKind::SelfRef
                    | NodeKind::Ident { .. }
                    | NodeKind::Dot { .. }
                    | NodeKind::ArrayLit { .. }
                    | NodeKind::StructLit { .. }
            );
            crate::clone::children(ast, n, |c| found |= may_fail(ast, c));
            found
        }
        if let Some(&i) = inits.first() {
            let at = start(self.ast, i);
            let c = may_fail(self.ast, i);
            self.ast.surface.global_inits.insert(g, (at, c));
        }
    }
}

impl crate::parser::Parser<'_, '_> {
    /// A tail call in the body of a function with several results forwards
    /// them all, as `return f()` does (§7.1).
    pub(super) fn forward_tail_call(&mut self, b: NodeId) {
        let NodeKind::Block { tail: Some(t), .. } = self.ast.nodes[b].kind else {
            return;
        };
        let mut call = t;
        while let NodeKind::ProofBy { expr, .. } = self.ast.nodes[call].kind {
            call = expr;
        }
        if !matches!(self.ast.nodes[call].kind, NodeKind::Call { .. }) {
            return;
        }
        let line = self.ast.nodes[t].line;
        let r = self.ast.new_node(
            NodeKind::Return {
                vals: vec![t],
                from: String::new(),
                ns: TAIL_FORWARD.to_string(),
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

impl crate::parser::Parser<'_, '_> {
    /// Undoes the declaration of an imported module's `program main`.
    pub(super) fn forget_imported_main(&mut self, f: FnId) {
        let file = self.file_idx;
        let table = self.ast.ns_mut("");
        if let Some(fs) = table.function_map.get_mut("main") {
            fs.retain(|&g| g != f);
            if fs.is_empty() {
                table.function_map.remove("main");
            }
        }
        if table.decl_kinds.get("main").is_some_and(|k| k.1 == file) {
            table.decl_kinds.remove("main");
        }
        let sf = &mut self.ast.functions[f];
        sf.broken = true;
        sf.broken_sig = true;
    }
}
