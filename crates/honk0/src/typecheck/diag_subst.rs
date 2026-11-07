use std::collections::HashSet;

use crate::ast::*;
use crate::clone::origin_of;
use crate::clone::walk::{children, loc_of_node};
use crate::diag::{CompileError, DiagLoc, DiagRelated, Diagnostic, Line};
use crate::dump::dump_type;
use crate::token::ArrayKind;

use super::state::*;

pub fn breaks_with_value(ast: &Ast, body: NodeId) -> bool {
    let mut found = false;
    fn walk(ast: &Ast, n: NodeId, found: &mut bool) {
        if *found {
            return;
        }
        match &ast.nodes[n].kind {
            NodeKind::Break(Some(_)) => {
                *found = true;
                return;
            }
            NodeKind::ForLoop { iter, .. } => {
                walk(ast, *iter, found);
                return;
            }
            NodeKind::LoopExpr { .. }
            | NodeKind::While { .. }
            | NodeKind::EarlyBlock(_)
            | NodeKind::FunVal { .. } => return,
            _ => {}
        }
        children(ast, n, |c| walk(ast, c, found));
    }
    walk(ast, body, &mut found);
    found
}

pub fn is_branch_construct(ast: &Ast, n: NodeId) -> bool {
    matches!(
        ast.nodes[n].kind,
        NodeKind::IfExpr { .. }
            | NodeKind::MatchExpr { .. }
            | NodeKind::Block { .. }
            | NodeKind::EarlyBlock(_)
            | NodeKind::LoopExpr { .. }
    )
}

pub fn names_generic(ast: &Ast, tid: TypeId, name: &str) -> bool {
    match &ast.types[tid].kind {
        TypeKind::Generic { name: n, .. } => n == name,
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| names_generic(ast, a, name))
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            names_generic(ast, *sub, name)
        }
        TypeKind::Variant { adt, .. } => names_generic(ast, *adt, name),
        _ => false,
    }
}

impl<'a> TypeCheck<'a> {
    pub fn where_line(&self, l: Line) -> String {
        if l.file_idx >= self.ast.sources.len() {
            return "?".to_string();
        }
        format!("{}:{}", self.ast.sources[l.file_idx].0, l.line)
    }

    pub fn active_expansion_trace(&self) -> String {
        for pe in self.cur.nodepath.iter().rev() {
            let tr = &self.ast.nodes[pe.node].expansion_trace;
            if !tr.is_empty() {
                return tr.clone();
            }
        }
        String::new()
    }

    pub fn abandon(&self) -> ! {
        std::panic::panic_any(TcAbort::Abandoned)
    }

    pub fn error_line(&mut self, l: Line, msg: impl Into<String>) -> ! {
        let trace = self.active_expansion_trace();
        let chain = self.chain(&trace);
        self.error_in(DiagLoc::from(l), msg.into(), chain)
    }

    /// Reports at a `print`/`format` call's interpolated literal when it
    /// has one, else at the call.
    pub fn error_call(&mut self, n: NodeId, msg: impl Into<String>) -> ! {
        let msg = msg.into();
        // A default written out at a call is that call's (§7.1).
        if let Some(outer) = self.spelled_default_call(n)
            && let Some(rest) = msg.strip_prefix("cannot call ")
            && let Some(i) = [rest.find(": "), rest.find(", ")]
                .into_iter()
                .flatten()
                .min()
        {
            let callee = self.callee_written(outer);
            let l = self.callee_name_at(outer);
            self.error_line(l, format!("cannot call {callee}{}", &rest[i..]));
        }
        match self
            .ast
            .surface
            .fliteral_at
            .get(&self.ast.nodes[n].line)
            .copied()
        {
            Some(l) => self.error_line(l, msg),
            None => self.error(n, msg),
        }
    }

    pub fn error(&mut self, n: NodeId, msg: impl Into<String>) -> ! {
        let msg = msg.into();
        // A shrink the literal of `out.format(f"…")` runs is the call's.
        if msg.starts_with("cannot call ")
            && let Some(&l) = self.ast.surface.format_call_at.get(&self.ast.nodes[n].line)
        {
            self.error_line(l, msg);
        }
        let trace = if self.ast.nodes[n].expansion_trace.is_empty() {
            self.active_expansion_trace()
        } else {
            self.ast.nodes[n].expansion_trace.clone()
        };
        let chain = self.chain(&trace);
        let loc = loc_of_node(self.ast, n);
        self.error_in(loc.into(), msg, chain)
    }

    pub fn stdlib_location(&self, at: DiagLoc) -> bool {
        at.file_idx >= 0 && self.ast.stdlib_file(at.file_idx as usize)
    }

    pub fn library_call_location(&self, d: &mut Diagnostic) {
        if !self.stdlib_location(d.loc()) {
            return;
        }
        for i in 0..d.related.len() {
            let rloc = d.related[i].loc;
            if rloc.file_idx < 0 || self.stdlib_location(rloc) {
                continue;
            }
            let definition = d.loc();
            d.set_loc(rloc);
            d.related.insert(
                0,
                DiagRelated {
                    loc: definition,
                    message: "while checking this standard library expression".to_string(),
                },
            );
            return;
        }
    }

    /// Inside a specialization of `fn f<G: Cap>`, the instance's storage
    /// and types are named as the source names them: `G.cells`, `T<G>`.
    fn generic_names(&self, msg: String) -> String {
        for f in self.frames.iter().rev() {
            let Some(spec) = f.spec else { continue };
            let name = &self.ast.functions[self.ast.fnspecs[spec].sf].name;
            let Some((k, g)) = self
                .ast
                .surface
                .fn_inst
                .iter()
                .find(|(base, _)| {
                    name.strip_prefix(base.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with("__"))
                })
                .map(|(_, v)| v)
            else {
                continue;
            };
            let key = format!("__i{k}");
            let mut out = String::new();
            let mut rest = msg.as_str();
            while let Some(i) = rest.find(&key) {
                out.push_str(&rest[..i]);
                rest = &rest[i + key.len()..];
                if rest.starts_with("__") || rest.starts_with(|c: char| c.is_ascii_digit()) {
                    out.push_str(&key);
                } else if let Some(r) = rest.strip_prefix('_') {
                    out.push_str(&format!("{g}."));
                    rest = r;
                } else {
                    out.push_str(&key);
                }
            }
            out.push_str(rest);
            return out;
        }
        msg
    }

    /// A message about a generic type's declaration, in the source's names:
    /// `T<G>`, `G.cells`.
    pub fn declared_generically(&self, mut msg: String) -> String {
        for (base, (k, g)) in &self.ast.surface.fn_inst {
            if let Some(stem) = base.split("__i").next()
                && msg.contains(base.as_str())
            {
                msg = msg.replace(base.as_str(), &format!("{stem}<{g}>"));
                msg = msg.replace(&format!("__i{k}_"), &format!("{g}."));
            }
        }
        msg
    }

    pub fn error_in(&mut self, where_loc: DiagLoc, msg: String, chain: Vec<DiagRelated>) -> ! {
        let pending = std::mem::take(&mut self.cur.pendingwarnings);
        for w in pending {
            if w.cast.is_none() {
                self.print_warning(&w);
            }
        }
        let msg = self.generic_names(msg);
        let mut d = Diagnostic::from_loc(where_loc, msg, chain);
        self.library_call_location(&mut d);
        d.text = self.ast.diagnostic_text(&d, true);
        std::panic::panic_any(TcAbort::CompileError(CompileError::from_diag(d)))
    }

    pub fn incomplete_dot(&mut self, d: NodeId) -> ! {
        let obj = match &self.ast.nodes[d].kind {
            NodeKind::Dot { obj, .. } => *obj,
            _ => unreachable!(),
        };
        let mut is_enum = false;
        if let NodeKind::Ident { name, ns } = &self.ast.nodes[obj].kind
            && self.ast.nodes[obj].expansion_error.is_empty()
        {
            let name = name.clone();
            let ns = ns.clone();
            let mut fb = None;
            is_enum = self.lookup_var(&name, &ns, None).is_none()
                && self.lookup_type_param(&name, &mut fb).is_none()
                && fb.is_none()
                && self.ast.lookup_enum(&name, &ns).is_some();
        }
        if !is_enum {
            let ov = self.check_v(obj, None);
            self.ast.nodes[obj].expr_type = ov.ty;
        }
        self.abandon()
    }

    pub fn chain(&self, trace: &str) -> Vec<DiagRelated> {
        let mut out = Vec::new();
        Self::append_trace(&mut out, trace);
        self.instantiation_chain(&mut out);
        out
    }

    pub fn append_trace(chain: &mut Vec<DiagRelated>, mut trace: &str) {
        while !trace.is_empty() {
            if let Some(rest) = trace.strip_prefix("\n  ") {
                trace = rest;
            }
            if let Some(next) = trace.find("\n  ") {
                chain.push(DiagRelated {
                    loc: DiagLoc::default(),
                    message: trace[..next].to_string(),
                });
                trace = &trace[next..];
            } else {
                chain.push(DiagRelated {
                    loc: DiagLoc::default(),
                    message: trace.to_string(),
                });
                break;
            }
        }
    }

    pub fn instantiation_chain(&self, out: &mut Vec<DiagRelated>) {
        let chain_len = self
            .frames
            .iter()
            .filter(|f| f.sf.is_some() && !f.isfunval)
            .count();
        let mut nth = 0usize;
        let mut last_trace = "";
        for i in (1..self.frames.len()).rev() {
            let f = &self.frames[i];
            if !f.expansiontrace.is_empty() && f.expansiontrace != last_trace {
                Self::append_trace(out, &f.expansiontrace);
                last_trace = &f.expansiontrace;
            }
            if let Some(dfn) = f.defaultfn {
                let p_idx = f.defaultparam as usize;
                let pname = &self.ast.functions[dfn].params[p_idx].name;
                let qname = &self.ast.functions[dfn].qname;
                out.push(DiagRelated {
                    loc: DiagLoc::from(f.callline),
                    message: format!(
                        "in the default of parameter {} of {}, for the call at {}",
                        pname,
                        qname,
                        self.where_line(f.callline)
                    ),
                });
                continue;
            }
            if let Some(dfield) = &f.defaultfield {
                let dlit = f.defaultlit.unwrap();
                let lit_line = self.ast.nodes[dlit].line;
                let downer = f.defaultowner.unwrap();
                out.push(DiagRelated {
                    loc: DiagLoc::from(lit_line),
                    message: format!(
                        "in the default of field {} of {}, for the construction at {}",
                        dfield.name,
                        self.lit_type_str(dlit, downer),
                        self.where_line(lit_line)
                    ),
                });
                continue;
            }
            let Some(sf) = f.sf else {
                continue;
            };
            if f.isfunval {
                continue;
            }
            nth += 1;
            if chain_len > MAXCHAIN && nth > MAXCHAIN / 2 && nth <= chain_len - MAXCHAIN / 2 {
                if nth == MAXCHAIN / 2 + 1 {
                    out.push(DiagRelated {
                        loc: DiagLoc::default(),
                        message: format!("... {} more instantiations", chain_len - MAXCHAIN),
                    });
                }
                continue;
            }
            let mut s = "in fn ".to_string();
            if let Some(spec) = f.spec {
                let argtypes = self.ast.fnspecs[spec].arg_types.clone();
                let litparams = self.ast.fnspecs[spec].lit_params.clone();
                let bindings = self.ast.fnspecs[spec].bindings.clone();
                let fnvals = self.ast.fnspecs[spec].fn_vals.clone();
                self.dump_instance(&mut s, sf, &argtypes, &litparams, &bindings, &fnvals);
            } else {
                s.push_str(&self.ast.functions[sf].qname);
                s.push_str("()");
            }
            s.push_str(" instantiated from ");
            s.push_str(&self.where_line(f.callline));
            // At the start of the call expression, where a receiver is written.
            let loc = match f.call {
                Some(c) if self.ast.nodes[c].line == f.callline => loc_of_node(self.ast, c).into(),
                _ => DiagLoc::from(f.callline),
            };
            out.push(DiagRelated { loc, message: s });
        }
    }

    pub fn dump_instance(
        &self,
        s: &mut String,
        sf: FnId,
        argtypes: &[TypeId],
        litparams: &[usize],
        bindings: &[(String, TypeId)],
        fnvals: &[(String, FnValBind)],
    ) {
        s.push_str(&self.ast.functions[sf].qname);
        let mut listed = false;
        let mut item = |s: &mut String, n: &str| {
            s.push_str(if listed { ", " } else { "<" });
            s.push_str(n);
            s.push_str(" = ");
            listed = true;
        };
        let generics = self.ast.functions[sf].generics.clone();
        let params = self.ast.functions[sf].params.clone();
        for g in &generics {
            for (n, fb) in fnvals {
                if n != &g.name {
                    continue;
                }
                item(s, n);
                if let Some(named) = fb.named {
                    s.push_str(&self.ast.functions[named].qname);
                } else if let Some(fv) = fb.fv {
                    let fline = self.ast.nodes[fv].line;
                    s.push_str(&format!(
                        "{{block at {}:{}}} ",
                        self.where_line(fline),
                        fline.col
                    ));
                    s.pop();
                } else {
                    s.push('?');
                }
            }
            let named = params
                .iter()
                .any(|p| p.ty.is_some_and(|pt| names_generic(self.ast, pt, &g.name)));
            if named {
                continue;
            }
            for (n, t) in bindings {
                if n != &g.name {
                    continue;
                }
                item(s, n);
                self.dump_short(s, *t);
            }
        }
        if listed {
            s.push('>');
        }
        s.push('(');
        for (j, &at) in argtypes.iter().enumerate() {
            if j > 0 {
                s.push_str(", ");
            }
            if litparams.contains(&j) {
                s.push_str("literal ");
            }
            self.dump_short(s, at);
        }
        s.push(')');
    }

    pub fn dump_short(&self, s: &mut String, tid: TypeId) {
        let limit = s.len() + 200;
        dump_type(self.ast, tid, s, limit);
        if s.len() > limit {
            s.truncate(limit);
            s.push_str("...");
        }
    }

    pub fn warn(&mut self, n: NodeId, msg: impl Into<String>) {
        if self.quiet {
            return;
        }
        let loc: DiagLoc = loc_of_node(self.ast, n).into();
        let mut diag = Diagnostic::from_loc(loc, msg.into(), Vec::new());
        if self.stdlib_location(loc) {
            let tr = self.ast.nodes[n].expansion_trace.clone();
            diag.related = self.chain(&tr);
            self.library_call_location(&mut diag);
        }
        let w = Warning {
            diag,
            at: Some(origin_of(self.ast, n)),
            cast: None,
            redundant: false,
            dependson: None,
        };
        if self.warnings_held() {
            self.cur.pendingwarnings.push(w);
            return;
        }
        self.print_warning(&w);
    }

    pub fn warnings_held(&self) -> bool {
        !self.cur.looppasses.is_empty() || self.cur.joinprobes > 0
    }

    pub fn flush_warnings(&mut self) {
        let pending = std::mem::take(&mut self.cur.pendingwarnings);
        for w in pending {
            if w.cast.is_some() {
                self.castverdicts.push(w);
            } else {
                self.print_warning(&w);
            }
        }
    }

    pub fn print_warning(&mut self, w: &Warning) {
        let at = w.at.unwrap_or(0);
        if self.warned.insert((at, w.diag.message.clone())) {
            self.ast.warn(w.diag.clone());
        }
    }

    pub fn type_str(&self, tid: TypeId) -> String {
        if self.is_untyped_empty_array(Some(tid)) {
            return "[]".to_string();
        }
        crate::dump::type_str(self.ast, tid)
    }

    pub fn lit_type_str(&self, sl: NodeId, selft: TypeId) -> String {
        let mut s = self.type_str(selft);
        if let TypeKind::Enum { en, .. } = self.ast.types[selft].kind
            && matches!(self.ast.nodes[sl].kind, NodeKind::StructLit { .. })
            && let Some(vi) = self.ast.nodes[sl].variant
        {
            s.push('.');
            s.push_str(&self.ast.enums[en].variants[vi].name);
        }
        s
    }

    pub fn const_int(&mut self, n: NodeId, use_ctx: Option<&mut ConstUse>) -> Option<i64> {
        let mut value = Val::default();
        let mut literal = false;
        let mut visiting = HashSet::new();
        if !self.const_int_value(n, &mut value, &mut literal, &mut visiting, use_ctx) {
            return None;
        }
        Some(value.ival)
    }

    pub fn const_int_or_error(&mut self, n: NodeId, context: &'static str) -> i64 {
        let mut use_ctx = ConstUse {
            at: n,
            what: context,
            named: None,
        };
        if let Some(v) = self.const_int(n, Some(&mut use_ctx)) {
            v
        } else {
            self.error(
                n,
                format!("constant integer expression expected for {context}"),
            )
        }
    }

    pub fn array_size(&mut self, tid: TypeId) -> i64 {
        let (size, size_expr) = match self.ast.types[tid].kind {
            TypeKind::Array {
                size, size_expr, ..
            } => (size, size_expr),
            _ => return -1,
        };
        if size < 0
            && let Some(expr) = size_expr
        {
            let v = self.const_int_or_error(expr, "array size");
            if v < 0 {
                self.error(expr, "array size cannot be negative");
            }
            self.ast.set_type_array_size(tid, v);
            return v;
        }
        size
    }

    pub fn zero_size_kind(&mut self, tid: TypeId) -> Option<&'static str> {
        match &self.ast.types[tid].kind {
            TypeKind::Variant {
                adt,
                variant: Some(vi),
                ..
            } => {
                if let TypeKind::Enum { en, .. } = self.ast.types[*adt].kind
                    && empty_layout(&self.ast.enums[en].variants[*vi].fields)
                {
                    return Some("a variant type with no fields");
                }
                None
            }
            TypeKind::Array {
                akind: ArrayKind::Fixed | ArrayKind::Limited,
                ..
            } => {
                if self.array_size(tid) == 0 {
                    Some("a zero-length array")
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn no_zero_size_element(&mut self, tid: TypeId, l: Line) {
        if let Some(zs) = self.zero_size_kind(tid) {
            let ts = self.type_str(tid);
            self.error_line(l, format!("an element cannot be {zs}: {ts} (§3.4)"));
        }
    }

    pub fn const_expr_names<F: FnMut(&mut Self, NodeId, &'static str)>(
        &mut self,
        n: NodeId,
        what: &'static str,
        f: &mut F,
    ) {
        match self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => f(self, n, what),
            NodeKind::Unary { expr, .. } => self.const_expr_names(expr, what, f),
            NodeKind::Binary { lhs, rhs, .. } => {
                self.const_expr_names(lhs, what, f);
                self.const_expr_names(rhs, what, f);
            }
            NodeKind::Dot { obj, .. } => {
                if matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
                    f(self, obj, what);
                }
            }
            _ => {}
        }
    }

    pub fn size_names<F: FnMut(&mut Self, NodeId, &'static str)>(
        &mut self,
        tid: TypeId,
        f: &mut F,
    ) {
        if self.ast.types[tid].alias_use {
            return;
        }
        match self.ast.types[tid].kind.clone() {
            TypeKind::Array {
                akind,
                sub,
                size_expr,
                ..
            } => {
                if let Some(se) = size_expr {
                    let what = if akind == ArrayKind::Limited {
                        "array capacity"
                    } else {
                        "array size"
                    };
                    self.const_expr_names(se, what, f);
                }
                self.size_names(sub, f);
            }
            TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => self.size_names(sub, f),
            TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
                for a in args {
                    self.size_names(a, f);
                }
            }
            TypeKind::Variant { adt, .. } => self.size_names(adt, f),
            _ => {}
        }
    }
}
