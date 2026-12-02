use std::collections::{BTreeMap, HashSet};

use crate::ast::*;
use crate::clone::children;
use crate::diag::Line;

fn prog_decl(ast: &Ast, ns: &str, name: &str) -> bool {
    let Some(tab) = ast.find_ns(ns) else {
        return false;
    };
    if let Some(&(_, f)) = tab.decl_kinds.get(name)
        && ast.prelude_file != Some(f)
        && !ast.stdlib_file(f)
    {
        return true;
    }
    tab.function_map
        .get(name)
        .into_iter()
        .flatten()
        .any(|&fid| {
            let f = ast.functions[fid].line.file_idx;
            ast.prelude_file != Some(f) && !ast.stdlib_file(f)
        })
}

fn sorry_at(ast: &Ast, st: NodeId, cur_ns: &str, hs: bool, hstd: bool) -> Option<(Line, String)> {
    let NodeKind::Call { callee, args, .. } = &ast.nodes[st].kind else {
        return None;
    };
    let NodeKind::Ident { name, .. } = &ast.nodes[*callee].kind else {
        return None;
    };
    let mut line = ast.nodes[st].line;
    let same_line = ast.nodes[*callee].line == line;
    let ok = if name == "::sorry" {
        if same_line {
            line.col += 2;
        }
        !prog_decl(ast, "", "sorry")
    } else if name == "sorry" {
        !hs && !prog_decl(ast, cur_ns, "sorry") && !prog_decl(ast, "", "sorry")
    } else if name == "std::sorry" {
        if same_line {
            line.col += 5;
        }
        !hstd
            && !prog_decl(ast, cur_ns, "std")
            && !prog_decl(ast, "", "std")
            && !prog_decl(ast, "std", "sorry")
    } else if name == "::std::sorry" {
        if same_line {
            line.col += 7;
        }
        !prog_decl(ast, "std", "sorry")
    } else {
        false
    };
    if !ok {
        return None;
    }
    let reason = match args.first().map(|&a| &ast.nodes[a].kind) {
        Some(NodeKind::StrLit { val, .. }) => String::from_utf8_lossy(val).into_owned(),
        _ => String::new(),
    };
    Some((line, reason))
}

struct Collector<'a> {
    ast: &'a Ast,
    visited_fns: Vec<bool>,
    locs: HashSet<(usize, usize, usize)>,
    found: BTreeMap<(usize, usize, usize), String>,
}

impl<'a> Collector<'a> {
    fn add_generics(gs: &[GenericParam], hs: &mut bool, hstd: &mut bool) {
        for g in gs {
            *hs |= g.name == "sorry";
            *hstd |= g.name == "std";
        }
    }

    fn add_params(&mut self, ps: &[Param], ns: &str, hs: &mut bool, hstd: &mut bool) {
        for p in ps {
            if let Some(ty) = p.ty {
                self.walk_type(ty, ns, *hs, *hstd);
            }
            if let Some(d) = p.default_val {
                self.walk_node(d, ns, *hs, *hstd);
            }
        }
        for p in ps {
            *hs |= p.name == "sorry";
            *hstd |= p.name == "std";
        }
    }

    fn walk_type(&mut self, tid: TypeId, ns: &str, hs: bool, hstd: bool) {
        match &self.ast.types[tid].kind {
            TypeKind::Refined { base, pred } => {
                self.walk_type(*base, ns, hs, hstd);
                self.walk_node(*pred, ns, hs, hstd);
            }
            TypeKind::Array { sub, size_expr, .. } => {
                self.walk_type(*sub, ns, hs, hstd);
                if let Some(se) = size_expr {
                    self.walk_node(*se, ns, hs, hstd);
                }
            }
            TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
                self.walk_type(*sub, ns, hs, hstd);
            }
            TypeKind::Unresolved { args, .. }
            | TypeKind::Generic { args, .. }
            | TypeKind::Struct { args, .. }
            | TypeKind::Enum { args, .. } => {
                for &a in args {
                    self.walk_type(a, ns, hs, hstd);
                }
            }
            _ => {}
        }
    }

    fn block_decl_name(&self, nid: NodeId) -> Option<&str> {
        match &self.ast.nodes[nid].kind {
            NodeKind::FnDecl(fid) => Some(&self.ast.functions[*fid].name),
            NodeKind::StructDecl(sid) => Some(&self.ast.structs[*sid].name),
            NodeKind::EnumDecl(eid) => Some(&self.ast.enums[*eid].name),
            NodeKind::AliasDecl(aid) => Some(&self.ast.aliases[*aid].name),
            _ => None,
        }
    }

    fn note_by_stmt(&mut self, st: NodeId, ns: &str, hs: bool, hstd: bool) {
        match &self.ast.nodes[st].kind {
            NodeKind::Block { .. } => self.note_by(st, ns, hs, hstd),
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                self.walk_node(*cond, ns, hs, hstd);
                self.note_by_stmt(*then_b, ns, hs, hstd);
                if let Some(eb) = else_b {
                    self.note_by_stmt(*eb, ns, hs, hstd);
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                self.walk_node(*scrutinee, ns, hs, hstd);
                for arm in arms {
                    let ahs = hs || arm.pat.as_ref().is_some_and(|p| p.binder == "sorry");
                    let ahstd = hstd || arm.pat.as_ref().is_some_and(|p| p.binder == "std");
                    if let Some(b) = arm.body {
                        self.note_by_stmt(b, ns, ahs, ahstd);
                    }
                }
            }
            _ => {
                if let Some((l, r)) = sorry_at(self.ast, st, ns, hs, hstd) {
                    let raw = self.ast.nodes[st].line;
                    self.locs.insert((raw.file_idx, raw.line, raw.col));
                    let f = l.file_idx;
                    let root = self.ast.file_pkg.first().copied();
                    if self.ast.prelude_file != Some(f)
                        && self.ast.file_pkg.get(f).copied() == root
                        && !self.ast.stdlib_file(f)
                    {
                        self.found.entry((l.file_idx, l.line, l.col)).or_insert(r);
                    }
                }
                self.walk_node(st, ns, hs, hstd);
            }
        }
    }

    fn note_by(&mut self, b: NodeId, ns: &str, mut hs: bool, mut hstd: bool) {
        let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[b].kind else {
            self.note_by_stmt(b, ns, hs, hstd);
            return;
        };
        let mut var_sorry = false;
        let mut var_std = false;
        for &s in stmts {
            if let NodeKind::VarDecl { names, .. } = &self.ast.nodes[s].kind {
                var_sorry |= names.iter().any(|n| n == "sorry");
                var_std |= names.iter().any(|n| n == "std");
            } else if let Some(nm) = self.block_decl_name(s) {
                if nm == "sorry" && !var_sorry {
                    hs = true;
                }
                if nm == "std" && !var_std {
                    hstd = true;
                }
            }
        }
        for &s in stmts {
            if let NodeKind::VarDecl {
                names, ty, inits, ..
            } = &self.ast.nodes[s].kind
            {
                if let Some(t) = ty {
                    self.walk_type(*t, ns, hs, hstd);
                }
                for &ini in inits {
                    self.walk_node(ini, ns, hs, hstd);
                }
                hs |= names.iter().any(|n| n == "sorry");
                hstd |= names.iter().any(|n| n == "std");
            } else {
                if let Some(nm) = self.block_decl_name(s) {
                    hs |= nm == "sorry";
                    hstd |= nm == "std";
                }
                self.note_by_stmt(s, ns, hs, hstd);
            }
        }
        if let Some(t) = tail {
            self.note_by_stmt(*t, ns, hs, hstd);
        }
    }

    fn walk_fn(&mut self, fid: FnId, mut hs: bool, mut hstd: bool) {
        if self.visited_fns[fid] {
            return;
        }
        self.visited_fns[fid] = true;
        let sf = &self.ast.functions[fid];
        let ns = sf.ns.as_str();
        Self::add_generics(&sf.generics, &mut hs, &mut hstd);
        if sf.is_by_only {
            for (tid, tf) in self.ast.functions.iter().enumerate() {
                if tid != fid
                    && !tf.is_by_only
                    && !tf.is_nested
                    && tf.ns == sf.ns
                    && tf.name == sf.name
                    && tf.is_proof == sf.is_proof
                    && tf.is_spec == sf.is_spec
                    && ((sf.params.is_empty() && sf.generics.is_empty() && !sf.has_rets)
                        || super::demand_sigs::same_params(self.ast, fid, tid))
                {
                    Self::add_generics(&tf.generics, &mut hs, &mut hstd);
                    for p in &tf.params {
                        hs |= p.name == "sorry";
                        hstd |= p.name == "std";
                    }
                }
            }
        }
        self.add_params(&sf.params, ns, &mut hs, &mut hstd);
        for &rt in &sf.rets {
            self.walk_type(rt, ns, hs, hstd);
        }
        for c in &sf.contracts {
            self.walk_node(c.expr, ns, hs, hstd);
        }
        if let Some(body) = sf.body {
            self.walk_node(body, ns, hs, hstd);
        }
        if let Some(b) = sf.by_block {
            self.note_by(b, ns, hs, hstd);
        }
    }

    fn walk_node(&mut self, nid: NodeId, ns: &str, mut hs: bool, mut hstd: bool) {
        match &self.ast.nodes[nid].kind {
            NodeKind::FnDecl(fid) => self.walk_fn(*fid, hs, hstd),
            NodeKind::Block { stmts, tail, .. } => {
                let mut var_sorry = false;
                let mut var_std = false;
                for &s in stmts {
                    if let NodeKind::VarDecl { names, .. } = &self.ast.nodes[s].kind {
                        var_sorry |= names.iter().any(|n| n == "sorry");
                        var_std |= names.iter().any(|n| n == "std");
                    } else if let Some(nm) = self.block_decl_name(s) {
                        if nm == "sorry" && !var_sorry {
                            hs = true;
                        }
                        if nm == "std" && !var_std {
                            hstd = true;
                        }
                    }
                }
                for &s in stmts {
                    if let NodeKind::VarDecl {
                        names, ty, inits, ..
                    } = &self.ast.nodes[s].kind
                    {
                        if let Some(t) = ty {
                            self.walk_type(*t, ns, hs, hstd);
                        }
                        for &ini in inits {
                            self.walk_node(ini, ns, hs, hstd);
                        }
                        hs |= names.iter().any(|n| n == "sorry");
                        hstd |= names.iter().any(|n| n == "std");
                    } else {
                        if let Some(nm) = self.block_decl_name(s) {
                            hs |= nm == "sorry";
                            hstd |= nm == "std";
                        }
                        self.walk_node(s, ns, hs, hstd);
                    }
                }
                if let Some(t) = tail {
                    self.walk_node(*t, ns, hs, hstd);
                }
            }
            NodeKind::ForLoop {
                var,
                idx_var,
                var_type,
                idx_type,
                iter,
                body,
                ..
            } => {
                if let Some(t) = var_type {
                    self.walk_type(*t, ns, hs, hstd);
                }
                if let Some(t) = idx_type {
                    self.walk_type(*t, ns, hs, hstd);
                }
                self.walk_node(*iter, ns, hs, hstd);
                let bhs = hs || var == "sorry" || idx_var == "sorry";
                let bhstd = hstd || var == "std" || idx_var == "std";
                self.walk_node(*body, ns, bhs, bhstd);
            }
            NodeKind::ConstFor {
                names,
                constants,
                types,
                inits,
                arms,
                body,
                ..
            } => {
                for &c in constants {
                    self.walk_node(c, ns, hs, hstd);
                }
                for &t in types {
                    self.walk_type(t, ns, hs, hstd);
                }
                let bhs = hs || names.iter().any(|n| n == "sorry");
                let bhstd = hstd || names.iter().any(|n| n == "std");
                for fi in inits {
                    self.walk_node(fi.val, ns, bhs, bhstd);
                }
                for arm in arms {
                    let ahs = bhs || arm.pat.as_ref().is_some_and(|p| p.binder == "sorry");
                    let ahstd = bhstd || arm.pat.as_ref().is_some_and(|p| p.binder == "std");
                    if let Some(b) = arm.body {
                        self.walk_node(b, ns, ahs, ahstd);
                    }
                }
                if let Some(b) = body {
                    self.walk_node(*b, ns, bhs, bhstd);
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                self.walk_node(*scrutinee, ns, hs, hstd);
                for arm in arms {
                    let ahs = hs || arm.pat.as_ref().is_some_and(|p| p.binder == "sorry");
                    let ahstd = hstd || arm.pat.as_ref().is_some_and(|p| p.binder == "std");
                    if let Some(b) = arm.body {
                        self.walk_node(b, ns, ahs, ahstd);
                    }
                }
            }
            NodeKind::FunVal { params, body, .. } => {
                let mut fhs = hs;
                let mut fhstd = hstd;
                self.add_params(params, ns, &mut fhs, &mut fhstd);
                self.walk_node(*body, ns, fhs, fhstd);
            }
            NodeKind::WithExpr {
                handler_args,
                inline_members,
                body,
                ..
            } => {
                for &a in handler_args {
                    self.walk_node(a, ns, hs, hstd);
                }
                for m in inline_members {
                    let mut mhs = hs;
                    let mut mhstd = hstd;
                    self.add_params(&m.params, ns, &mut mhs, &mut mhstd);
                    self.walk_node(m.body, ns, mhs, mhstd);
                }
                let inst = self
                    .ast
                    .surface
                    .with_instances
                    .get(&nid)
                    .map(String::as_str);
                self.walk_node(
                    *body,
                    ns,
                    hs || inst == Some("sorry"),
                    hstd || inst == Some("std"),
                );
            }
            NodeKind::AsCast { expr, ty, .. } => {
                self.walk_node(*expr, ns, hs, hstd);
                self.walk_type(*ty, ns, hs, hstd);
            }
            NodeKind::AssertStmt { expr, by_block } => {
                self.walk_node(*expr, ns, hs, hstd);
                if let Some(b) = by_block {
                    self.note_by(*b, ns, hs, hstd);
                }
            }
            NodeKind::ProofBy { expr, by_block } => {
                self.walk_node(*expr, ns, hs, hstd);
                self.note_by(*by_block, ns, hs, hstd);
            }
            NodeKind::CalcStmt(steps) => {
                for st in steps {
                    if let Some(l) = st.lhs {
                        self.walk_node(l, ns, hs, hstd);
                    }
                    self.walk_node(st.rhs, ns, hs, hstd);
                    if let Some(b) = st.by_block {
                        self.note_by(b, ns, hs, hstd);
                    }
                }
            }
            _ => children(self.ast, nid, |c| self.walk_node(c, ns, hs, hstd)),
        }
    }
}

pub fn collect_sorries(ast: &mut Ast) {
    let mut c = Collector {
        ast,
        visited_fns: vec![false; ast.functions.len()],
        locs: HashSet::new(),
        found: BTreeMap::new(),
    };
    for &nid in &ast.topdecls {
        if let NodeKind::VarDecl {
            is_global: true,
            ns,
            ty,
            inits,
            ..
        } = &ast.nodes[nid].kind
        {
            if let Some(t) = ty {
                c.walk_type(*t, ns, false, false);
            }
            for &ini in inits {
                c.walk_node(ini, ns, false, false);
            }
        }
    }
    for s in &ast.structs {
        let mut hs = false;
        let mut hstd = false;
        Collector::add_generics(&s.generics, &mut hs, &mut hstd);
        for f in &s.fields {
            if let Some(t) = f.ty {
                c.walk_type(t, &s.ns, hs, hstd);
            }
            if let Some(d) = f.default_val {
                c.walk_node(d, &s.ns, hs, hstd);
            }
        }
        for &inv in &s.invariants {
            c.walk_node(inv, &s.ns, hs, hstd);
        }
    }
    for e in &ast.enums {
        let mut hs = false;
        let mut hstd = false;
        Collector::add_generics(&e.generics, &mut hs, &mut hstd);
        for v in &e.variants {
            for f in &v.fields {
                if let Some(t) = f.ty {
                    c.walk_type(t, &e.ns, hs, hstd);
                }
                if let Some(d) = f.default_val {
                    c.walk_node(d, &e.ns, hs, hstd);
                }
            }
        }
        for &inv in &e.invariants {
            c.walk_node(inv, &e.ns, hs, hstd);
        }
    }
    for a in &ast.aliases {
        let mut hs = false;
        let mut hstd = false;
        Collector::add_generics(&a.generics, &mut hs, &mut hstd);
        c.walk_type(a.ty, &a.ns, hs, hstd);
    }
    for ef in &ast.effects {
        let mut hs = false;
        let mut hstd = false;
        Collector::add_generics(&ef.generics, &mut hs, &mut hstd);
        for m in &ef.members {
            let mut mhs = hs;
            let mut mhstd = hstd;
            Collector::add_generics(&m.generics, &mut mhs, &mut mhstd);
            c.add_params(&m.params, &ef.ns, &mut mhs, &mut mhstd);
            for ct in &m.contracts {
                c.walk_node(ct.expr, &ef.ns, mhs, mhstd);
            }
            if let Some(d) = m.default {
                c.walk_node(d, &ef.ns, mhs, mhstd);
            }
        }
    }
    for h in &ast.handlers {
        let mut hs = false;
        let mut hstd = false;
        Collector::add_generics(&h.generics, &mut hs, &mut hstd);
        c.add_params(&h.params, &h.ns, &mut hs, &mut hstd);
        for m in &h.members {
            let mut mhs = hs;
            let mut mhstd = hstd;
            c.add_params(&m.params, &h.ns, &mut mhs, &mut mhstd);
            c.walk_node(m.body, &h.ns, mhs, mhstd);
        }
    }
    for fid in 0..ast.functions.len() {
        if !ast.functions[fid].is_nested {
            c.walk_fn(fid, false, false);
        }
    }
    for fid in 0..ast.functions.len() {
        c.walk_fn(fid, false, false);
    }
    let locs = c.locs;
    let warnings = c
        .found
        .into_iter()
        .map(|((file_idx, line, col), r)| {
            (
                Line {
                    file_idx,
                    line,
                    col,
                },
                r,
            )
        })
        .collect();
    ast.surface.sorry_locs = locs;
    ast.surface.sorry_warnings = warnings;
}
