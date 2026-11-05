use std::collections::HashMap;

use crate::ast::{Ast, Field, GenericParam, Import, NodeId, NodeKind, Param, SStruct, TypeId};
use crate::diag::{Diagnostic, Line};
use crate::lexer::Lexer;
use crate::token::TType;

pub mod expr;
pub mod fndecl;
pub mod primary;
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
    pub cur_fn: Option<usize>,
    pub fn_depth: i32,
    pub loop_depth: i32,
    pub block_depth: i32,
    pub in_cond: bool,
    pub stmt_level: bool,
    pub stmt_ended: bool,
    pub had_error: bool,
    pub bail_out: bool,
    pub imports: Vec<Import>,
    pub local_import_aliases: HashMap<String, String>,
    pub file_verified: Vec<String>,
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
            cur_fn: None,
            fn_depth: 0,
            loop_depth: 0,
            block_depth: 0,
            in_cond: false,
            stmt_level: false,
            stmt_ended: false,
            had_error: false,
            bail_out: false,
            imports: Vec::new(),
            local_import_aliases: HashMap::new(),
            file_verified: Vec::new(),
        }
    }

    pub fn loc(&self) -> Line {
        self.lex.loc()
    }

    pub fn prev_loc(&self) -> Line {
        self.lex.prev_loc()
    }

    pub fn end_loc(&self) -> Line {
        Line::new(self.lex.loc().line, self.file_idx, self.lex.tok_end_col())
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

    pub fn fail(&mut self, msg: impl Into<String>) {
        let l = self.loc();
        self.fail_at(l, msg);
    }

    pub fn fail_at(&mut self, l: Line, msg: impl Into<String>) {
        self.had_error = true;
        self.ast
            .report(Diagnostic::new(l.file_idx, l.line, l.col, msg));
    }

    pub fn fail_at_span(
        &mut self,
        l: Line,
        end_line: usize,
        end_col: usize,
        msg: impl Into<String>,
    ) {
        self.had_error = true;
        let mut d = Diagnostic::new(l.file_idx, l.line, l.col, msg);
        d.end_line = end_line;
        d.end_col = end_col;
        self.ast.report(d);
    }

    pub fn warn_at(&mut self, l: Line, msg: impl Into<String>) {
        self.ast
            .warn(Diagnostic::new(l.file_idx, l.line, l.col, msg));
    }

    pub fn is_generic(&self, name: &str) -> bool {
        self.current_generics.iter().any(|g| g == name)
    }

    pub fn resolve_ns(&self, ns: &str) -> String {
        if ns == "::" {
            return String::new();
        }
        if let Some((first, rest)) = ns.split_once("::") {
            if let Some(target) = self.local_import_aliases.get(first) {
                return format!("{target}::{rest}");
            }
        } else if let Some(target) = self.local_import_aliases.get(ns) {
            return target.clone();
        }
        if ns.is_empty() {
            return self.current_ns.clone();
        }
        ns.to_string()
    }

    pub fn check_not_redeclared(&mut self, ns: &str, name: &str, kind: &str, l: Line) {
        if let Some(table) = self.ast.find_ns(ns) {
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

    pub fn expect(&mut self, t: TType) {
        if self.lex.token == t {
            self.advance();
        } else {
            let msg = format!("expected '{}', found '{}'", t.name(), self.tok_str());
            self.fail(msg);
        }
    }

    pub fn expect_context(&mut self, t: TType, context: &str) {
        if self.lex.token == t {
            self.advance();
        } else {
            let msg = format!(
                "expected '{}' in {}, found '{}'",
                t.name(),
                context,
                self.tok_str()
            );
            self.fail(msg);
        }
    }

    pub fn expect_closing_angle(&mut self) {
        if self.lex.token == TType::Shr {
            self.lex.token = TType::Gt;
        } else if self.lex.token == TType::Gt {
            self.advance();
        } else {
            let msg = format!("expected '>', found '{}'", self.tok_str());
            self.fail(msg);
        }
    }

    pub fn expect_ident(&mut self) -> String {
        if self.lex.token == TType::Ident {
            let name = self.lex.attr.clone();
            self.advance();
            name
        } else {
            let msg = format!("expected identifier, found '{}'", self.tok_str());
            self.fail(msg);
            String::new()
        }
    }

    pub fn expect_ident_context(&mut self, context: &str) -> String {
        if self.lex.token == TType::Ident {
            let name = self.lex.attr.clone();
            self.advance();
            name
        } else {
            let msg = format!(
                "expected identifier in {}, found '{}'",
                context,
                self.tok_str()
            );
            self.fail(msg);
            String::new()
        }
    }

    pub fn can_recover_at_semi(&self) -> bool {
        self.block_depth == 0
    }

    pub fn starts_next(&mut self, declaration: bool) -> bool {
        match self.lex.token {
            TType::Let | TType::Var | TType::Const | TType::Extern | TType::Export => true,
            TType::Fn => self.lex.next == TType::Ident || self.lex.next == TType::ColonColon,
            TType::Import | TType::Namespace | TType::Struct | TType::Enum | TType::Type => {
                declaration
            }
            TType::If
            | TType::Match
            | TType::Loop
            | TType::While
            | TType::For
            | TType::Guard
            | TType::Defer
            | TType::Return
            | TType::Break
            | TType::Continue => !declaration,
            _ => {
                declaration
                    && (self.is_contextual("pub")
                        || self.is_contextual("tracked")
                        || (self.is_contextual("effect") && self.lex.next == TType::Ident)
                        || (self.is_contextual("handler") && self.lex.next == TType::Ident)
                        || self.is_contextual("verified")
                        || self.is_contextual("spec")
                        || self.is_contextual("proof")
                        || self.is_contextual("property"))
            }
        }
    }

    pub fn resync(&mut self) {
        let start_pos = self.lex.tok_pos;
        let mut depth: i32 = 0;
        while self.lex.token != TType::Eof {
            match self.lex.token {
                TType::Semi if depth == 0 => {
                    self.advance();
                    return;
                }
                TType::LCurly => depth += 1,
                TType::RCurly => {
                    if depth > 0 {
                        depth -= 1;
                        if depth == 0 {
                            self.advance();
                            return;
                        }
                    } else {
                        self.advance();
                        return;
                    }
                }
                _ => {
                    if depth == 0 && self.lex.tok_pos != start_pos && self.starts_next(true) {
                        return;
                    }
                }
            }
            self.advance();
        }
    }

    pub fn skip_body(&mut self) {
        let mut depth: i32 = 1;
        while self.lex.token != TType::Eof && depth > 0 {
            match self.lex.token {
                TType::LCurly => depth += 1,
                TType::RCurly => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                }
                _ => {
                    if depth == 1 && self.starts_next(true) {
                        return;
                    }
                }
            }
            self.advance();
        }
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
                    opaque: false,
                };
            }
        }
    }

    pub fn parse_qualified_name(&mut self) -> (String, String) {
        let cur_ns = self.current_ns.clone();
        if self.lex.token == TType::ColonColon {
            self.advance();
            let name = self.expect_ident_context("qualified name");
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
            if self.is_contextual("effect") {
                self.advance();
            }
            let name = self.expect_ident_context("generic parameter list");
            if params.iter().any(|p: &GenericParam| p.name == name) {
                self.fail(format!("duplicate type parameter name: {name}"));
            }
            let bound = if self.lex.token == TType::Colon {
                self.advance();
                Some(self.parse_type(false))
            } else {
                None
            };
            self.current_generics.push(name.clone());
            params.push(GenericParam {
                name,
                bound,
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

    pub fn parse_generics(&mut self) -> (Vec<String>, Vec<Option<TypeId>>) {
        let params = self.parse_generic_params();
        let names = params.iter().map(|p| p.name.clone()).collect();
        let bounds = params.into_iter().map(|p| p.bound).collect();
        (names, bounds)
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
                        line,
                    )
                } else {
                    (
                        fields.clone(),
                        self.ast.structs[existing_id].fields.clone(),
                        self.ast.structs[existing_id].line,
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
