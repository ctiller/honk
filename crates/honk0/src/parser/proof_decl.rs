//! A proof declaration (`proof name(...) expr`, or one proved by a `by`
//! block), parsed as a function the proof eraser removes.

use crate::ast::*;
use crate::parser::Parser;
use crate::token::TType;

use super::fndecl::*;

impl Parser<'_, '_> {
    pub fn parse_proof_decl(
        &mut self,
        nested: bool,
        is_pub: bool,
        verified: VerifiedMode,
    ) -> NodeId {
        let line = self.loc();
        let doc = self.lex.leading_doc.clone();
        self.advance();
        if self.lex.token == TType::Fn {
            self.fail("proof declarations do not take 'fn': write 'proof name(...) expr'");
            self.advance();
        }
        let first_type = self.ast.types.len();
        let saved = self.current_generics.len();
        let name_at = self.loc();
        let (ns, name, generics) =
            if self.lex.token == TType::Ident || self.lex.token == TType::ColonColon {
                let (ns, name) = if nested {
                    let n = self.expect_ident_context("proof declaration");
                    (self.current_ns.clone(), n)
                } else {
                    self.parse_decl_name("proof declaration")
                };
                let generics = self.parse_generic_params();
                (ns, name, generics)
            } else {
                (self.current_ns.clone(), String::new(), Vec::new())
            };
        let qname = Ast::qualified_name(&ns, &name);
        let params = self.parse_params();
        let mut contracts = self.parse_contracts(false);

        let mut verified_props = match verified {
            VerifiedMode::None => Vec::new(),
            VerifiedMode::Verified(v) => v,
        };
        for p in &self.file_verified {
            if !verified_props.contains(p) {
                verified_props.push(p.clone());
            }
        }

        let fn_id = self.ast.functions.len();
        self.ast.functions.push(SFunction {
            name: name.clone(),
            ns: ns.clone(),
            qname,
            cname: String::new(),
            dylib: String::new(),
            is_pub,
            is_nested: nested,
            is_extern: false,
            is_export: false,
            is_rec: false,
            nonrec_read: Default::default(),
            is_thread: false,
            is_spec: false,
            is_property: false,
            is_proof: true,
            is_demand: false,
            is_by_only: false,
            checkfree: false,
            reads_all_tops: false,
            takes_loc: false,
            verified_props,
            outer: self.cur_fn,
            generics: generics.clone(),
            params,
            has_rets: false,
            rets: Vec::new(),
            has_effect_row: false,
            effects: Vec::new(),
            contracts: Vec::new(),
            body: None,
            by_block: None,
            broken: false,
            broken_sig: false,
            handled_original: None,
            specs: Vec::new(),
            line,
            name_at: line,
            end: line,
            doc,
        });

        let mut body = None;
        let mut by_block = None;
        self.fn_depth += 1;
        let saved_fn = self.cur_fn.replace(fn_id);
        let at_by_or_semi = self.at_evidence() || self.lex.token == TType::Semi;
        if at_by_or_semi {
            let has_ensures = contracts.iter().any(|c| c.kind == ContractKind::Ensures);
            if name.is_empty() && !has_ensures {
                self.fail_at(line, "an unnamed proof must state a proposition");
            }
            if self.at_evidence() {
                self.advance();
                by_block = Some(self.parse_by_block());
            }
        } else {
            // (a body block's `by` is the proof's evidence, read below, not
            // evidence on the block)
            let saved_by = std::mem::replace(&mut self.in_by, false);
            let mut prop = if self.lex.token == TType::LCurly {
                self.parse_block_expr()
            } else {
                self.parse_expr()
            };
            if let NodeKind::ProofBy {
                expr: inner,
                by_block: bb,
            } = self.ast.nodes[prop].kind
            {
                prop = inner;
                by_block = Some(bb);
            }
            let b = if matches!(self.ast.nodes[prop].kind, NodeKind::Block { .. }) {
                prop
            } else {
                let blk = self.ast.new_node(
                    NodeKind::Block {
                        stmts: Vec::new(),
                        tail: Some(prop),
                        broken_at: -1,
                    },
                    line,
                );
                self.ast.finish(blk, self.prev_loc())
            };
            body = Some(b);
            contracts.extend(self.parse_contracts(false));
            self.in_by = saved_by;
            if self.at_evidence() {
                self.advance();
                by_block = Some(self.parse_by_block());
            }
        }
        if self.lex.token == TType::Semi {
            self.advance();
        }
        self.cur_fn = saved_fn;
        self.fn_depth -= 1;

        let end = self.prev_loc();
        self.current_generics.truncate(saved);
        self.bind_generic_names(first_type, &generics);

        let is_by_only = body.is_none() && by_block.is_some() && !name.is_empty();
        // A `by`-only proof completes the declaration of its name (§4.1).
        if !nested && !name.is_empty() && !is_by_only {
            self.check_one_kind(&ns, &name, "proof", name_at);
        }
        let sf = &mut self.ast.functions[fn_id];
        sf.contracts = contracts;
        sf.is_demand = body.is_some();
        sf.is_by_only = is_by_only;
        sf.body = body;
        sf.by_block = by_block;
        sf.end = end;

        if !nested && !name.is_empty() {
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

    /// Whether a quantifier (`forall x: T, P` or `exists x: T, P`, proofs
    /// §4.1) begins here.
    pub fn at_quantifier(&self) -> bool {
        (self.is_contextual("forall") || self.is_contextual("exists"))
            && self.lex.next == TType::Ident
    }

    /// A quantifier, kept as a call of `forall` or `exists` whose arguments
    /// are its binders, as declarations, and then its body, which extends as
    /// far as it can; `by` after it belongs to the enclosing statement.
    pub fn parse_quantifier(&mut self) -> NodeId {
        let line = self.loc();
        let kw = self.lex.attr.clone();
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: kw,
                ns: String::new(),
            },
            line,
        );
        self.advance();
        let mut args = Vec::new();
        loop {
            let at = self.loc();
            let name = self.expect_ident();
            self.expect(TType::Colon);
            let ty = self.parse_type(false);
            let decl = self.ast.new_node(
                NodeKind::VarDecl {
                    is_var: false,
                    is_const: false,
                    is_global: false,
                    is_pub: false,
                    by_ref: false,
                    results: false,
                    names: vec![name],
                    ns: String::new(),
                    ty: Some(ty),
                    inits: vec![],
                    doc: String::new(),
                },
                at,
            );
            args.push(self.ast.finish(decl, self.prev_loc()));
            self.expect(TType::Comma);
            if !(self.lex.token == TType::Ident && self.lex.next == TType::Colon) {
                break;
            }
        }
        let body = if self.at_quantifier() {
            self.parse_quantifier()
        } else {
            self.parse_binary(1)
        };
        args.push(body);
        let id = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args,
                trailing: None,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }
}

impl Parser<'_, '_> {
    /// A concrete struct completing open declarations of its name inherits
    /// or repeats their `tracked`, `root`, and `discharge requires` markers;
    /// adding one they lack, or a `discharge requires` differing from theirs,
    /// is a typecheck-phase error (proofs §4.4). `st` is the struct so far
    /// (the open declarations' fold, or a concrete struct written first);
    /// `new` is the declaration completing it: open, tracked, root.
    pub(super) fn check_demand_markers(
        &mut self,
        st: StructId,
        new: (bool, bool, bool),
        dreq: Option<NodeId>,
        name_loc: crate::diag::Line,
    ) {
        let (is_open, is_tracked, is_root) = new;
        let s = &self.ast.structs[st];
        let differs = match (dreq, s.discharge_req) {
            (Some(a), Some(b)) => {
                crate::dump::expr_str(self.ast, a) != crate::dump::expr_str(self.ast, b)
            }
            (Some(_), None) => !is_open && s.is_open,
            _ => false,
        };
        // (a concrete struct written before its open declarations is judged
        // only on its `discharge requires`: it holds no record of which
        // markers it wrote itself)
        let added =
            s.is_open && !is_open && ((is_tracked && !s.is_tracked) || (is_root && !s.is_root));
        if differs || added {
            let msg = format!("struct {} has markers that do not match its demand", s.name);
            let at = if s.is_open { name_loc } else { s.name_at };
            self.ast.surface.deferred.push((at, msg));
        }
    }
}

impl Parser<'_, '_> {
    pub fn at_evidence(&self) -> bool {
        self.is_contextual("by") && matches!(self.lex.next, TType::LCurly | TType::Ident)
    }

    /// Block evidence, or a named call desugared to its sole statement (§4.7).
    pub fn parse_by_block(&mut self) -> NodeId {
        let saved = std::mem::replace(&mut self.in_by, true);
        let b = if self.lex.token == TType::LCurly {
            self.parse_block_expr()
        } else {
            let at = self.loc();
            let context = (self.in_cond, self.stmt_level, self.stmt_ended);
            (self.in_cond, self.stmt_level, self.stmt_ended) = (true, false, false);
            let mut call = self.parse_primary();
            // Evidence ends at the first call; a following parenthesized
            // expression may begin the next statement after a block.
            if !matches!(self.ast.nodes[call].kind, NodeKind::Call { .. })
                && self.lex.token == TType::LParen
            {
                self.advance();
                call = self.parse_call_rest(call, Vec::new(), self.ast.nodes[call].line);
            }
            (self.in_cond, self.stmt_level, self.stmt_ended) = context;
            let named = match &self.ast.nodes[call].kind {
                NodeKind::Call {
                    callee,
                    trailing: None,
                    ..
                } => {
                    matches!(self.ast.nodes[*callee].kind, NodeKind::Ident { .. })
                }
                _ => false,
            };
            if !named {
                self.fail_at(at, "expected a named proof call after 'by'");
            }
            let b = self.ast.new_node(
                NodeKind::Block {
                    stmts: vec![call],
                    tail: None,
                    broken_at: 0,
                },
                at,
            );
            self.ast.finish(b, self.prev_loc())
        };
        self.in_by = saved;
        b
    }

    /// `use e;` in a `by` block (proofs §4.1, language §14.1), kept as a
    /// call of `use` with the witness as its one argument.
    pub(super) fn parse_use_stmt(&mut self) -> NodeId {
        let line = self.loc();
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: self.lex.attr.clone(),
                ns: String::new(),
            },
            line,
        );
        self.advance();
        let e = self.parse_expr();
        self.expect_context(TType::Semi, "use statement");
        let id = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args: vec![e],
                trailing: None,
            },
            line,
        );
        self.ast.finish(id, self.prev_loc())
    }
}
