use std::collections::HashMap;

use crate::ast::{Ast, Field, GenericParam, Import, NodeId, NodeKind, Param, SStruct, TypeId};
use crate::diag::Line;
use crate::lexer::Lexer;
use crate::token::TType;

pub mod capability;
pub mod destructure;
pub mod expr;
pub mod fndecl;
mod fstr;
pub mod primary;
mod proof_decl;
mod recover;
pub mod stmt;
pub mod top;
pub mod types;

pub use fndecl::{ExternPrefix, FnRole, VerifiedMode};

pub struct Parser<'a, 'b> {
    pub lex: Lexer<'a>,
    pub ast: &'b mut Ast,
    pub file_idx: usize,
    pub file_ns: String,
    pub current_ns: String,
    pub current_generics: Vec<String>,
    /// By position in `current_generics`: whether that parameter has a
    /// capability bound (effects §3.7). An entry is written as its
    /// parameter is pushed, after cutting this to the push position.
    pub current_generic_capability: Vec<bool>,
    /// The `const for` binders around the parse position (§6.5).
    pub binders: Vec<String>,
    pub cur_fn: Option<usize>,
    pub fn_depth: i32,
    pub loop_depth: i32,
    pub block_depth: i32,
    pub in_cond: bool,
    /// The next block is a loop body, whose contracts come first (§6.4).
    pub loop_body: bool,
    /// The next statement may be a loop contract.
    pub contract_ok: bool,
    /// Parsing the fields of a struct or enum body.
    pub in_fields: bool,
    pub stmt_level: bool,
    pub stmt_ended: bool,
    /// The last parenthesized expression parsed, with its `(`.
    pub last_paren: Option<(NodeId, Line)>,
    pub had_error: bool,
    pub bail_out: bool,
    last_fail_pos: usize,
    fails_here: u32,
    pub imports: Vec<Import>,
    pub local_import_aliases: HashMap<String, String>,
    pub file_verified: Vec<String>,
    pub parsing_program: bool,
    pub parsing_atomic: bool,
    pub in_requires_contract: bool,
    pub cur_param_lifetimes: Vec<(String, bool)>,
    pub pending_lifetime_rels: Vec<(TType, bool, String, String)>,
    /// Temporaries destructuring has named (language §4.4).
    pub destructure_temps: usize,
    /// Statements a declaration produced beyond its first, for the block.
    pub extra_stmts: Vec<NodeId>,
    /// The node each relation a `requires` clause wrote evaluated to, in
    /// step with the relations it pushed.
    pub lifetime_rel_nodes: Vec<NodeId>,
}

impl<'a, 'b> Parser<'a, 'b> {
    pub fn new(lex: Lexer<'a>, ast: &'b mut Ast, file_idx: usize) -> Self {
        Self {
            lex,
            ast,
            file_idx,
            file_ns: String::new(),
            current_ns: String::new(),
            current_generics: Vec::new(),
            current_generic_capability: Vec::new(),
            binders: Vec::new(),
            cur_fn: None,
            fn_depth: 0,
            loop_depth: 0,
            block_depth: 0,
            in_cond: false,
            loop_body: false,
            contract_ok: false,
            in_fields: false,
            stmt_level: false,
            stmt_ended: false,
            last_paren: None,
            had_error: false,
            bail_out: false,
            last_fail_pos: usize::MAX,
            fails_here: 0,
            imports: Vec::new(),
            local_import_aliases: HashMap::new(),
            file_verified: Vec::new(),
            parsing_program: false,
            parsing_atomic: false,
            in_requires_contract: false,
            cur_param_lifetimes: Vec::new(),
            pending_lifetime_rels: Vec::new(),
            destructure_temps: 0,
            extra_stmts: Vec::new(),
            lifetime_rel_nodes: Vec::new(),
        }
    }

    pub fn loc(&self) -> Line {
        self.lex.loc()
    }

    pub fn prev_loc(&self) -> Line {
        self.lex.prev_loc()
    }

    pub fn advance(&mut self) {
        self.lex.advance(self.ast);
    }

    pub fn peek_next_next_type(&mut self) -> TType {
        self.lex.peek_next_next_type(self.ast)
    }

    pub fn is_contextual(&self, kw: &str) -> bool {
        self.lex.token == TType::Ident && self.lex.attr == kw
    }

    pub fn is_next_contextual(&self, kw: &str) -> bool {
        self.lex.next == TType::Ident && self.lex.nextattr == kw
    }

    pub fn tok_str(&self) -> String {
        match self.lex.token {
            TType::Ident | TType::IntLit | TType::FltLit => self.lex.attr.clone(),
            TType::StrLit => "string literal".to_string(),
            _ => self.lex.token.name().to_string(),
        }
    }

    pub fn is_generic(&self, name: &str) -> bool {
        self.current_generics.iter().any(|g| g == name)
    }

    /// `ns` is the `::`-joined qualifier segments of a written name.
    pub fn resolve_ns(&self, ns: &str) -> String {
        if let Some((first, rest)) = ns.split_once("::") {
            if let Some(target) = self.local_import_aliases.get(first) {
                return format!("{target}::{rest}");
            }
        } else if let Some(target) = self.local_import_aliases.get(ns) {
            return target.clone();
        }
        ns.to_string()
    }

    /// Two declarations of one name in one namespace are an error unless
    /// both are functions (language §11.1); the program's and the standard
    /// library's are checked apart, the program's hiding the other's. Whether
    /// this side declared the name already.
    pub fn check_one_kind(&mut self, ns: &str, name: &str, kind: &'static str, l: Line) -> bool {
        let file = self.file_idx;
        let key = if self.ast.stdlib_file(file) {
            format!("\u{0}{name}")
        } else {
            name.to_string()
        };
        let table = self.ast.ns_mut(ns);
        match table.decl_kinds.get(&key).copied() {
            None => {
                table.decl_kinds.insert(key, (kind, file));
                false
            }
            Some((k, _)) => {
                let same = k == kind && !matches!(kind, "program" | "proof");
                if !same && !(k == "function" && kind == "function") {
                    let qname = Ast::qualified_name(ns, name);
                    let an = if k.starts_with(['a', 'e', 'i', 'o', 'u']) {
                        "an"
                    } else {
                        "a"
                    };
                    self.fail_at(l, format!("name already declared: {qname} is {an} {k}"));
                }
                true
            }
        }
    }

    /// `by` names no type (language §14.1).
    pub fn check_type_name(&mut self, name: &str, l: Line) {
        if name == "by" {
            self.fail_at(l, "by cannot name a type (§14.1)");
        }
    }

    pub fn check_not_redeclared(&mut self, ns: &str, name: &str, kind: &str, l: Line) {
        let one = match kind {
            "type" | "struct" | "enum" | "alias" => {
                self.check_type_name(name, l);
                "type"
            }
            "global" => "global",
            "handler" => "handler",
            _ => "capability",
        };
        let had = self.check_one_kind(ns, name, one, l);
        if had && let Some(table) = self.ast.find_ns(ns) {
            let redeclared = match kind {
                "type" | "struct" | "enum" | "alias" => table.type_name_exists(name),
                "global" => table.global_map.contains_key(name),
                "effect" => table.effect_map.contains_key(name),
                "handler" => table.handler_map.contains_key(name),
                _ => table.type_name_exists(name) || table.global_map.contains_key(name),
            };
            if redeclared {
                let qname = Ast::qualified_name(ns, name);
                let msg = match kind {
                    "type" | "struct" | "enum" | "alias" => {
                        format!("type name already declared: {qname}")
                    }
                    "global" => format!("global name already declared: {qname}"),
                    "effect" => format!("effect name already declared: {qname}"),
                    "handler" => format!("handler name already declared: {qname}"),
                    _ => format!("{kind} already declared: {qname}"),
                };
                self.fail_at(l, msg);
            }
        }
    }

    /// A block-local declaration's own type parameters, then those of the
    /// enclosing functions (`outer`, the names around it): every type and
    /// static-function parameter for a struct or enum (`all`), whose
    /// nominal identity includes every enclosing argument, used or not;
    /// otherwise, and for a capability parameter, those its types from
    /// `first_type` on name. It is generic over them too, each bound as the
    /// enclosing instance binds it (language §3.2).
    pub fn with_enclosing_generics(
        &self,
        first_type: usize,
        outer: &[String],
        mut generics: Vec<GenericParam>,
        line: Line,
        all: bool,
    ) -> Vec<GenericParam> {
        for (k, g) in outer.iter().enumerate() {
            if generics.iter().any(|p| &p.name == g) {
                continue;
            }
            let capability = self.current_generic_capability.get(k) == Some(&true);
            let named = (all && !capability)
                || (first_type..self.ast.types.len()).any(|i| {
                    matches!(&self.ast.types[i].kind,
                    crate::ast::TypeKind::Unresolved { name, .. }
                    | crate::ast::TypeKind::Generic { name, .. } if name == g)
                });
            if named {
                generics.push(GenericParam {
                    name: g.clone(),
                    bound: None,
                    default: None,
                    braced: false,
                    captured: true,
                    line,
                });
            }
        }
        generics
    }

    pub fn bind_generic_names(&mut self, first_type: usize, generics: &[GenericParam]) {
        for i in first_type..self.ast.types.len() {
            let match_generic = match &self.ast.types[i].kind {
                crate::ast::TypeKind::Unresolved { name, .. } => {
                    generics.iter().any(|g| g.name == *name)
                }
                _ => false,
            };
            if match_generic
                && let crate::ast::TypeKind::Unresolved {
                    name,
                    ns,
                    args,
                    varmode,
                    expansion_binding,
                    expansion_error,
                } = std::mem::replace(&mut self.ast.types[i].kind, crate::ast::TypeKind::Void)
            {
                self.ast.types[i].kind = crate::ast::TypeKind::Generic {
                    name,
                    ns,
                    args,
                    varmode,
                    expansion_binding,
                    expansion_error,
                };
            }
        }
    }

    pub fn parse_qualified_name(&mut self) -> (String, String) {
        let cur_ns = self.current_ns.clone();
        if self.lex.token == TType::ColonColon {
            self.advance();
            let name = self.expect_ident_context("qualified name");
            // `::A::b`: b in the global namespace's A.
            if self.lex.token == TType::ColonColon && self.lex.next == TType::Ident {
                let mut segs = vec![name];
                while self.lex.token == TType::ColonColon && self.lex.next == TType::Ident {
                    self.advance();
                    segs.push(self.expect_ident_context("qualified name"));
                }
                // Kept absolute: `::A::b` is b in the global namespace's A
                // (language §11.1), never the current namespace's A.
                return (cur_ns, format!("::{}", segs.join("::")));
            }
            (cur_ns, format!("::{name}"))
        } else {
            let first = self.expect_ident_context("name");
            if self.lex.token == TType::ColonColon {
                let mut segs = vec![first];
                while self.lex.token == TType::ColonColon {
                    self.advance();
                    segs.push(self.expect_ident_context("qualified name"));
                }
                let name = segs.pop().unwrap();
                let ns_raw = segs.join("::");
                let ns = self.resolve_ns(&ns_raw);
                (cur_ns, format!("{ns}::{name}"))
            } else {
                (cur_ns, first)
            }
        }
    }

    /// A struct, enum, or type declared in a block takes no namespace (§3.2).
    pub fn no_local_namespace(&mut self, is_local: bool) {
        if is_local && (self.lex.token == TType::ColonColon || self.lex.next == TType::ColonColon) {
            let at = self.loc();
            self.fail_at(at, "a type declared in a block takes no namespace (§3.2)");
        }
    }

    pub fn parse_decl_name(&mut self, what: &str) -> (String, String) {
        if self.lex.token == TType::ColonColon {
            self.advance();
            let name = self.expect_ident_context(what);
            self.current_ns = String::new();
            (String::new(), name)
        } else {
            let first = self.expect_ident_context(what);
            if self.lex.token == TType::ColonColon {
                let mut segs = vec![first];
                while self.lex.token == TType::ColonColon {
                    self.advance();
                    segs.push(self.expect_ident_context(what));
                }
                let name = segs.pop().unwrap();
                let ns_raw = segs.join("::");
                let ns = self.resolve_ns(&ns_raw);
                self.current_ns = ns.clone();
                (ns, name)
            } else {
                (self.current_ns.clone(), first)
            }
        }
    }

    pub fn parse_storage_name(&mut self, context: &str) -> (String, String) {
        let (ns, mut name) = self.parse_qualified_name();
        while self.lex.token == TType::Dot {
            self.advance();
            let part = self.expect_ident_context(context);
            name = format!("{name}.{part}");
        }
        (ns, name)
    }

    pub fn parse_generic_params(&mut self) -> Vec<GenericParam> {
        if self.lex.token != TType::Lt {
            return Vec::new();
        }
        self.advance();
        let mut params = Vec::new();
        while self.lex.token != TType::Gt
            && self.lex.token != TType::Shr
            && self.lex.token != TType::Eof
        {
            let l = self.loc();
            let braced = if self.lex.token == TType::LCurly {
                self.advance();
                true
            } else {
                false
            };
            if self.is_contextual("effect") {
                self.advance();
            }
            let name_at = self.loc();
            let name = self.expect_ident_context("generic parameter list");
            self.check_type_name(&name, name_at);
            if params.iter().any(|p: &GenericParam| p.name == name) {
                self.fail_at(l, format!("duplicate type parameter name: {name}"));
            } else if self.current_generics.contains(&name) || self.binders.contains(&name) {
                // No type-level name shadows another (§11.1, §6.5).
                let msg = format!("generic parameter {name} shadows a type-level name around it");
                self.fail_at(name_at, msg);
            }
            let bound = if self.lex.token == TType::Colon {
                self.advance();
                Some(self.parse_type(false))
            } else {
                None
            };
            let default = if self.lex.token == TType::Assign {
                self.advance();
                Some(self.parse_type(false))
            } else {
                if params.iter().any(|p: &GenericParam| p.default.is_some()) {
                    let d = params
                        .iter()
                        .rev()
                        .find(|p: &&GenericParam| p.default.is_some())
                        .map(|p| p.name.clone())
                        .unwrap_or_default();
                    // A typecheck-phase error (§7.1), reported after parsing.
                    let msg = format!(
                        "generic parameter {name} has no default but follows the defaulted {d} (§7.1)"
                    );
                    self.ast.surface.deferred.push((l, msg));
                }
                None
            };
            self.current_generic_capability
                .truncate(self.current_generics.len());
            self.current_generic_capability
                .push(bound.is_some() && !braced);
            self.current_generics.push(name.clone());
            if braced {
                self.expect(TType::RCurly);
            }
            params.push(GenericParam {
                name,
                bound,
                default,
                braced,
                captured: false,
                line: l,
            });
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_closing_angle();
        params
    }

    pub fn parse_tyargs(&mut self) -> Vec<TypeId> {
        if self.lex.token != TType::Lt {
            return Vec::new();
        }
        self.advance();
        let mut args = Vec::new();
        while self.lex.token != TType::Gt
            && self.lex.token != TType::Shr
            && self.lex.token != TType::Eof
        {
            let pos_before = self.lex.tok_pos;
            args.push(self.parse_type(false));
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
            if self.lex.tok_pos == pos_before {
                break;
            }
        }
        self.expect_closing_angle();
        args
    }

    pub fn parse_params(&mut self) -> Vec<Param> {
        self.expect(TType::LParen);
        let mut params = Vec::new();
        while self.lex.token != TType::RParen && self.lex.token != TType::Eof {
            let pos_before = self.lex.tok_pos;
            let pline = self.loc();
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
            let name = self.expect_ident_context("parameter list");
            if params.iter().any(|p: &Param| p.name == name) {
                self.fail_at(pline, format!("duplicate parameter name: {name}"));
            }
            let ty = if self.lex.token == TType::Colon {
                self.advance();
                Some(self.parse_type(false))
            } else {
                None
            };
            let default_val = if self.lex.token == TType::Assign {
                self.advance();
                Some(self.parse_expr())
            } else {
                None
            };
            params.push(Param {
                name,
                ty,
                default_val,
                is_var,
                is_tracked,
                line: pline,
            });
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
            if self.lex.tok_pos == pos_before {
                break;
            }
        }
        self.expect(TType::RParen);
        params
    }

    pub fn parse_field_list(&mut self, context: &str) -> Vec<Field> {
        let saved = std::mem::replace(&mut self.in_fields, true);
        let fields = self.parse_fields(context);
        self.in_fields = saved;
        fields
    }

    fn parse_fields(&mut self, context: &str) -> Vec<Field> {
        let mut fields = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            if self.is_contextual("discharge")
                || self.is_contextual("invariant")
                || self.lex.token == TType::DotDot
            {
                break;
            }
            let pos_before = self.lex.tok_pos;
            let fline = self.loc();
            let fdoc = self.lex.leading_doc.clone();
            if self.lex.token == TType::Pad {
                self.advance();
                let pad_size = if self.lex.token == TType::IntLit {
                    let sz = self.lex.ival;
                    self.advance();
                    sz
                } else {
                    -1
                };
                fields.push(Field {
                    name: String::new(),
                    ty: None,
                    default_val: None,
                    is_const: false,
                    is_spec: false,
                    is_pad: true,
                    pad_size,
                    line: fline,
                    doc: fdoc,
                });
            } else {
                let constq = self.lex.token == TType::Const;
                let letq = self.lex.token == TType::Let;
                let is_spec = self.is_contextual("spec");
                if constq || letq || is_spec {
                    self.advance();
                }
                let fline = self.loc();
                let fname = self.expect_ident_context(context);
                if fields.iter().any(|f: &Field| !f.is_pad && f.name == fname) {
                    self.fail_at(fline, format!("duplicate field name: {fname}"));
                }
                self.expect(TType::Colon);
                let mut fty = self.parse_type(false);
                if constq {
                    fty = self.ast.const_of(fty);
                }
                let default_val = if self.lex.token == TType::Assign {
                    self.advance();
                    Some(self.parse_expr())
                } else {
                    None
                };
                fields.push(Field {
                    name: fname,
                    ty: Some(fty),
                    default_val,
                    is_const: constq || letq,
                    is_spec,
                    is_pad: false,
                    pad_size: -1,
                    line: fline,
                    doc: fdoc,
                });
            }
            if self.lex.token == TType::Comma {
                self.advance();
            } else {
                break;
            }
            if self.lex.tok_pos == pos_before {
                break;
            }
        }
        fields
    }

    pub fn finish_struct_decl(&mut self, st_in: SStruct, name_loc: Line, is_local: bool) -> NodeId {
        let SStruct {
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
            line,
            end,
            doc,
            ..
        } = st_in;
        if let Some(existing_id) = self
            .ast
            .find_ns(&ns)
            .and_then(|t| t.struct_map.get(&name).copied())
        {
            let ex_open = self.ast.structs[existing_id].is_open;
            if ex_open || is_open {
                let (open_fields, concrete_fields, concrete_line) = if ex_open && !is_open {
                    (
                        self.ast.structs[existing_id].fields.clone(),
                        fields.clone(),
                        name_loc,
                    )
                } else {
                    (
                        fields.clone(),
                        self.ast.structs[existing_id].fields.clone(),
                        self.ast.structs[existing_id].name_at,
                    )
                };
                if ex_open != is_open {
                    for df in &open_fields {
                        if !df.is_pad
                            && !df.is_spec
                            && !concrete_fields
                                .iter()
                                .any(|cf| !cf.is_pad && cf.name == df.name)
                        {
                            self.fail_at(
                                concrete_line,
                                format!("struct {name} is missing demanded field '{}'", df.name),
                            );
                        }
                    }
                }
                self.check_demand_markers(
                    existing_id,
                    (is_open, is_tracked, is_root),
                    discharge_req,
                    name_loc,
                );
                let st = &mut self.ast.structs[existing_id];
                if ex_open && !is_open {
                    let mut merged = fields;
                    for df in &st.fields {
                        if df.is_spec && !merged.iter().any(|f| f.name == df.name) {
                            merged.push(df.clone());
                        }
                    }
                    st.fields = merged;
                    st.is_open = false;
                    st.is_root |= is_root;
                    st.is_tracked |= is_tracked;
                    st.invariants.extend(invariants);
                    if st.discharge_req.is_none() {
                        st.discharge_req = discharge_req;
                    }
                    st.line = line;
                    st.end = end;
                } else {
                    for df in fields {
                        if !st.fields.iter().any(|f| f.name == df.name) {
                            st.fields.push(df);
                        }
                    }
                    // Open declarations fold together, and the concrete
                    // struct inherits their markers (proofs §4.4).
                    st.is_root |= is_root;
                    st.is_tracked |= is_tracked;
                    st.invariants.extend(invariants);
                    if st.discharge_req.is_none() {
                        st.discharge_req = discharge_req;
                    }
                }
                let node_id = self.ast.new_node(NodeKind::StructDecl(existing_id), line);
                return self.ast.finish(node_id, end);
            }
        }

        self.check_not_redeclared(&ns, &name, "type", name_loc);
        let struct_id = self.ast.structs.len();
        self.ast.structs.push(SStruct {
            name: name.clone(),
            ns: ns.clone(),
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
            name_at: name_loc,
            end,
            doc,
        });
        self.ast.ns_mut(&ns).struct_map.insert(name, struct_id);

        let node_id = self.ast.new_node(NodeKind::StructDecl(struct_id), line);
        self.ast.finish(node_id, end);
        if !is_local {
            self.ast.topdecls.push(node_id);
        }
        node_id
    }
}
