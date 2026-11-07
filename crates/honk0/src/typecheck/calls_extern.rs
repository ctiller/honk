use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::children;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

pub fn is_c_keyword(n: &str) -> bool {
    matches!(
        n,
        "auto"
            | "break"
            | "case"
            | "char"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extern"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "register"
            | "restrict"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "struct"
            | "switch"
            | "typedef"
            | "union"
            | "unsigned"
            | "void"
            | "volatile"
            | "while"
            | "_Alignas"
            | "_Alignof"
            | "_Atomic"
            | "_Bool"
            | "_Complex"
            | "_Generic"
            | "_Imaginary"
            | "_Noreturn"
            | "_Static_assert"
            | "_Thread_local"
    )
}

fn scan_foreign_from(ast: &Ast, n: NodeId, names: &mut HashSet<String>, foreign: &mut bool) {
    if *foreign {
        return;
    }
    match &ast.nodes[n].kind {
        NodeKind::Return { from, .. } => {
            if !from.is_empty() && !names.contains(from) {
                *foreign = true;
            }
            return;
        }
        NodeKind::FnDecl(sf_id) => {
            names.insert(ast.functions[*sf_id].name.clone());
            if let Some(body) = ast.functions[*sf_id].body {
                scan_foreign_from(ast, body, names, foreign);
            }
        }
        _ => {}
    }
    children(ast, n, |c| scan_foreign_from(ast, c, names, foreign));
}

impl<'a> TypeCheck<'a> {
    pub fn text_fn(&self) -> Option<FnId> {
        for f in self.frames.iter().rev() {
            if let Some(sf) = f.sf {
                return Some(sf);
            }
        }
        None
    }

    pub fn checkfree_callee(&mut self, at: NodeId, callee: FnId) {
        let Some(t) = self.text_fn() else {
            return;
        };
        if !self.ast.functions[t].checkfree {
            return;
        }
        if self.ast.functions[callee].checkfree || self.ast.functions[callee].is_extern {
            return;
        }
        // A capability member is checkfree only as its capability declares
        // it (effects §3.1), whatever a handler's body for it does.
        let t_qname = self.ast.functions[t].qname.clone();
        let callee_qname = if self.ast.functions[callee].qname.starts_with("__honk_op_") {
            self.callee_written(at)
        } else {
            self.ast.functions[callee].qname.clone()
        };
        self.error(
            at,
            format!(
                "verified(checkfree) fn {} calls {}, which is not checkfree: the bounds checks left in it would run inside {} (§4.1)",
                t_qname, callee_qname, t_qname
            ),
        );
    }

    pub fn extern_value_ok(&mut self, t: TypeId, why: &mut String) -> bool {
        if self.holds_index_t(t) {
            *why =
                "C code is not checked against the array an index type names (§3.11)".to_string();
            return false;
        }
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(storage) => {
                if *storage == IntStorage::Varint {
                    *why = "varints have no C form".to_string();
                    return false;
                }
                return true;
            }
            TypeKind::PrimFloat { .. } | TypeKind::PrimBool => return true,
            TypeKind::Ref { .. } | TypeKind::Slice { .. } => {
                *why = "nested references and slices do not cross".to_string();
                return false;
            }
            _ => {}
        }
        if self.class_of(t) != SizeClass::Fixed {
            *why = "only fixed-size values cross by value".to_string();
            return false;
        }
        if !self.is_flat(t) {
            *why = "values holding references do not cross".to_string();
            return false;
        }
        true
    }

    pub fn extern_param_ok(&mut self, t: TypeId, why: &mut String) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Ref {
                sub,
                optional,
                len_storage,
                ..
            } => {
                if *optional || len_storage.is_some() {
                    *why = "only plain references cross".to_string();
                    return false;
                }
                let sub_id = *sub;
                if let TypeKind::Array {
                    akind: ArrayKind::Grow,
                    sub: arr_sub,
                    ..
                } = &self.ast.types[sub_id].kind
                {
                    let elem_sub = *arr_sub;
                    return self.extern_value_ok(elem_sub, why);
                }
                self.extern_value_ok(sub_id, why)
            }
            TypeKind::Slice { sub } => {
                let sub_id = *sub;
                self.extern_value_ok(sub_id, why)
            }
            _ => self.extern_value_ok(t, why),
        }
    }

    pub fn dylib_value_ok(&mut self, sf: FnId, t: TypeId, why: &mut String) -> bool {
        if self.ast.functions[sf].dylib.is_empty()
            || matches!(
                self.ast.types[t].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            )
        {
            return true;
        }
        let padded = self.reaches(t, &|tc, tid| {
            if let TypeKind::Struct { st, .. } = &tc.ast.types[tid].kind {
                for f in &tc.ast.structs[*st].fields {
                    if f.is_pad {
                        return true;
                    }
                }
            }
            false
        });
        if !padded {
            return true;
        }
        *why = "a struct with pad passes by value unlike the library's own struct, whose padding the calling convention leaves out; pass it by reference (§7.10)".to_string();
        false
    }

    pub fn check_extern_spec(&mut self, spec: FnSpecId) {
        let sf = self.ast.fnspecs[spec].sf;
        let sf_line = self.ast.functions[sf].line;
        let sf_name = self.ast.functions[sf].name.clone();
        let sf_cname = self.ast.functions[sf].cname.clone();
        if !self.ast.functions[sf].generics.is_empty() {
            self.error_line(sf_line, format!("extern fn {} cannot be generic", sf_name));
        }
        let mut ident = !sf_cname.is_empty() && !sf_cname.starts_with(|c: char| c.is_ascii_digit());
        for c in sf_cname.chars() {
            if !(c.is_ascii_alphanumeric() || c == '_') {
                ident = false;
            }
        }
        if !ident {
            self.error_line(
                sf_line,
                format!(
                    "extern fn {}: C symbol \"{}\" is not a C identifier",
                    sf_name, sf_cname
                ),
            );
        } else if is_c_keyword(&sf_cname) {
            self.error_line(
                sf_line,
                format!(
                    "extern fn {}: C symbol {} is a C keyword",
                    sf_name, sf_cname
                ),
            );
        }
        let params = self.ast.functions[sf].params.clone();
        for (i, p) in params.iter().enumerate() {
            if p.ty.is_none() {
                self.error_line(
                    sf_line,
                    format!("extern fn {}: parameter {} needs a type", sf_name, p.name),
                );
            }
            let pt = self.ast.fnspecs[spec].arg_types[i];
            self.validate_type(pt, sf_line, ValidPos::Param as i32);
            let mut why = String::new();
            if !self.extern_param_ok(pt, &mut why) || !self.dylib_value_ok(sf, pt, &mut why) {
                let pt_str = self.type_str(pt);
                self.error_line(
                    sf_line,
                    format!(
                        "extern fn {}: parameter {} of type {} cannot cross to C: {}",
                        sf_name, p.name, pt_str, why
                    ),
                );
            }
            let p_line = if p.line.line != 0 { p.line } else { sf_line };
            let vd = self.ast.new_var_def(p.name.clone(), p_line);
            self.ast.vardefs[vd].ty = Some(pt);
            self.ast.vardefs[vd].is_param = true;
            self.ast.vardefs[vd].owner_spec = Some(spec);
            self.ast.fnspecs[spec].params.push(vd);
        }
        if self.ast.functions[sf].rets.len() > 1 {
            self.error_line(
                sf_line,
                format!("extern fn {} returns at most one value", sf_name),
            );
        }
        self.ast.fnspecs[spec].rets.clear();
        let rets = self.ast.functions[sf].rets.clone();
        for rt in rets {
            let t = self.subst(rt);
            self.validate_type(t, sf_line, ValidPos::Local as i32);
            let mut why = String::new();
            if !self.extern_value_ok(t, &mut why) || !self.dylib_value_ok(sf, t, &mut why) {
                let t_str = self.type_str(t);
                self.error_line(
                    sf_line,
                    format!("extern fn {} cannot return {}: {}", sf_name, t_str, why),
                );
            }
            self.ast.fnspecs[spec].rets.push(t);
        }
        self.ast.fnspecs[spec].rets_known = true;
        self.ast.fnspecs[spec].in_progress = false;
    }

    pub fn check_export(&mut self, sf: FnId) {
        if self.ast.functions[sf].broken_sig {
            self.abandon();
        }
        let sf_line = self.ast.functions[sf].line;
        let sf_name = self.ast.functions[sf].name.clone();
        let sf_cname = self.ast.functions[sf].cname.clone();
        if self.ast.functions[sf].is_nested || self.ast.functions[sf].is_extern {
            self.error_line(
                sf_line,
                format!("export fn {}: must be a top-level Goose function", sf_name),
            );
        }
        if !self.ast.functions[sf].generics.is_empty() {
            self.error_line(sf_line, format!("export fn {}: cannot be generic", sf_name));
        }
        if sf_cname.is_empty() {
            self.error_line(sf_line, format!("export fn {}: needs a C symbol", sf_name));
        }
        if sf_cname == "main" || sf_cname == "goose_init" || sf_cname == "goose_exit" {
            self.error_line(
                sf_line,
                format!("export fn {}: C symbol {} is reserved", sf_name, sf_cname),
            );
        }
        if sf_cname.starts_with("gs_") {
            self.error_line(
                sf_line,
                format!(
                    "export fn {}: C symbols beginning with gs_ are reserved for Goose internals",
                    sf_name
                ),
            );
        }
        let valid_ident = |n: &str| -> bool {
            if n.is_empty()
                || n.starts_with('_')
                || !n.starts_with(|c: char| c.is_ascii_alphabetic())
            {
                return false;
            }
            n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if !valid_ident(&sf_cname) {
            self.error_line(
                sf_line,
                format!("export fn {}: C symbol must be a C identifier", sf_name),
            );
        }
        if is_c_keyword(&sf_cname) {
            self.error_line(
                sf_line,
                format!("export fn {}: C symbol cannot be a C keyword", sf_name),
            );
        }
        for (idx, other) in self.ast.functions.iter().enumerate() {
            if idx != sf && other.is_export && other.cname == sf_cname {
                self.error_line(
                    sf_line,
                    format!(
                        "export fn {}: C symbol {} is exported more than once",
                        sf_name, sf_cname
                    ),
                );
            }
        }
        let params = self.ast.functions[sf].params.clone();
        for p in &params {
            if p.ty.is_none() {
                self.error_line(
                    sf_line,
                    format!("export fn {}: parameter {} needs a type", sf_name, p.name),
                );
            }
            if p.default_val.is_some() {
                self.error_line(
                    sf_line,
                    format!(
                        "export fn {}: parameter {} cannot have a default",
                        sf_name, p.name
                    ),
                );
            }
        }
        let mut names = HashSet::new();
        names.insert(sf_name.clone());
        let mut foreign = false;
        if let Some(body) = self.ast.functions[sf].body {
            scan_foreign_from(self.ast, body, &mut names, &mut foreign);
        }
        if foreign {
            self.error_line(
                sf_line,
                format!(
                    "export fn {}: cannot use return ... from across the C boundary",
                    sf_name
                ),
            );
        }
        if self.ast.functions[sf].specs.len() != 1 {
            self.error_line(
                sf_line,
                format!(
                    "export fn {}: could not resolve one concrete function signature",
                    sf_name
                ),
            );
        }
        let spec = self.ast.functions[sf].specs[0];
        if self.ast.fnspecs[spec].failed {
            self.abandon();
        }
        if self.ast.fnspecs[spec].params.len() != params.len() {
            self.error_line(
                sf_line,
                format!(
                    "export fn {}: could not resolve one concrete function signature",
                    sf_name
                ),
            );
        }
        let arg_types = self.ast.fnspecs[spec].arg_types.clone();
        for (i, &t) in arg_types.iter().enumerate() {
            self.validate_type(t, sf_line, ValidPos::Param as i32);
            let mut why = String::new();
            if !self.extern_param_ok(t, &mut why) {
                let t_str = self.type_str(t);
                self.error_line(
                    sf_line,
                    format!(
                        "export fn {}: parameter {} of type {} cannot cross to C: {}",
                        sf_name, params[i].name, t_str, why
                    ),
                );
            }
            let resizable = |k: &TypeKind| {
                matches!(
                    k,
                    TypeKind::Array {
                        akind: ArrayKind::Grow | ArrayKind::GrowShrink,
                        ..
                    }
                )
            };
            let pointee = match &self.ast.types[t].kind {
                TypeKind::Ref { sub, .. } => *sub,
                _ => t,
            };
            if resizable(&self.ast.types[pointee].kind) {
                self.error_line(
                    sf_line,
                    format!("export fn {sf_name}: parameter {} is a resizable array, which is prohibited at the export boundary (§7.11)", params[i].name),
                );
            } else if self.ast.types[t].carries_pool(&self.ast.types) {
                self.error_line(
                    sf_line,
                    format!("export fn {}: parameter {} uses a reusable pool and has no public C representation", sf_name, params[i].name),
                );
            }
            if let TypeKind::Ref { sub, .. } = &self.ast.types[t].kind
                && let TypeKind::Array {
                    akind: ArrayKind::Grow,
                    sub: arr_sub,
                    ..
                } = &self.ast.types[*sub].kind
                && is_u8(&self.ast.types[*arr_sub])
            {
                self.error_line(
                            sf_line,
                            format!("export fn {}: parameter {} is a Goose string builder and cannot be passed from C", sf_name, params[i].name),
                        );
            }
        }
        if self.ast.fnspecs[spec].rets.len() > 1 {
            self.error_line(
                sf_line,
                format!("export fn {}: returns at most one value", sf_name),
            );
        }
        if !self.ast.functions[sf].has_rets && !self.ast.fnspecs[spec].rets.is_empty() {
            self.error_line(
                sf_line,
                format!(
                    "export fn {}: a returned value needs an explicit return type",
                    sf_name
                ),
            );
        }
        let spec_rets = self.ast.fnspecs[spec].rets.clone();
        for t in spec_rets {
            self.validate_type(t, sf_line, ValidPos::Local as i32);
            if let TypeKind::Slice { sub } = &self.ast.types[t].kind
                && is_u8(&self.ast.types[*sub])
            {
                if !self.ast.types[t].cq {
                    self.error_line(
                        sf_line,
                        format!(
                            "export fn {}: a returned u8 slice must be read-only (const u8[:])",
                            sf_name
                        ),
                    );
                }
                continue;
            }
            let mut why = String::new();
            if !self.extern_value_ok(t, &mut why) {
                let t_str = self.type_str(t);
                self.error_line(
                    sf_line,
                    format!(
                        "export fn {}: cannot return {} to C: {}",
                        sf_name, t_str, why
                    ),
                );
            }
        }
    }

    pub fn check_spec_body(
        &mut self,
        spec: FnSpecId,
        mut argvals: Option<&mut Vec<Val>>,
        callline: Line,
        call: Option<NodeId>,
    ) {
        let cur_d = self.cur_depth() as usize;
        self.cyclerounds.push(CycleRound {
            scopebase: cur_d,
            changed: false,
        });
        self.check_spec_body_once(spec, argvals.as_deref_mut(), callline, call);
        while self.ast.fnspecs[spec].in_cycle && self.cycle_head(spec) == spec {
            // The rounds repeat "until roots and writability stabilize"
            // (§7.8). Each round can only add roots, and a result's roots
            // are drawn from its function's parameters, so the union settles
            // within a round per parameter and result; more means honk0's
            // rounds are not monotone.
            let height: usize = self.ast.fnspecs[spec]
                .cycle_members
                .iter()
                .map(|&m| {
                    let sf = &self.ast.functions[self.ast.fnspecs[m].sf];
                    (sf.params.len() + 1) * (sf.rets.len() + 1)
                })
                .sum();
            if self.ast.fnspecs[spec].rounds as usize >= 8 + height {
                let sf_name = self.ast.functions[self.ast.fnspecs[spec].sf].name.clone();
                self.error_line(
                    callline,
                    format!("the recursive cycle through {sf_name} does not settle (honk0's rounds are not monotone)"),
                );
            }
            let mut broken: i32 =
                self.threadedclasses.values().filter(|tc| tc.broken).count() as i32;
            let members = self.ast.fnspecs[spec].cycle_members.clone();
            for &m in &members {
                let rec = std::mem::take(&mut self.ast.fnspecs[m].record);
                self.ast.fnspecs[m].prev = Some(Box::new(rec));
                self.ast.fnspecs[m].stale = m != spec;
            }
            if let Some(cr) = self.cyclerounds.last_mut() {
                cr.changed = false;
            }
            self.check_spec_body_once(spec, argvals.as_deref_mut(), callline, call);
            for tc in self.threadedclasses.values() {
                if tc.broken {
                    broken -= 1;
                }
            }
            let outer = self.cyclerounds.last().is_some_and(|cr| cr.changed);
            let mut settled = broken == 0 && !outer;
            for &m in &members {
                if !self.ast.fnspecs[m].stale {
                    let rec = self.ast.fnspecs[m].record.clone();
                    let prev_rec = self.ast.fnspecs[m]
                        .prev
                        .as_deref()
                        .cloned()
                        .unwrap_or_default();
                    settled = settled && self.same_record(&rec, &prev_rec, m);
                }
            }
            for &m in &members {
                self.ast.fnspecs[m].prev = None;
            }
            if settled {
                break;
            }
        }
        self.cyclerounds.pop();
        if self.ast.fnspecs[spec].in_cycle && self.cycle_head(spec) == spec {
            self.share_cycle_env_reads(spec);
        }
    }

    pub fn same_record(&mut self, a: &FnRecord, b: &FnRecord, _spec: FnSpecId) -> bool {
        if a.relative_stores.len() != b.relative_stores.len() {
            return false;
        }
        for p in &a.relative_stores {
            if !b.relative_stores.iter().any(|q| {
                p.result == q.result
                    && p.source.same(&q.source, CompareMode::Cycle)
                    && p.destination.same(&q.destination, CompareMode::Cycle)
            }) {
                return false;
            }
        }
        if a.may_return != b.may_return {
            return false;
        }
        if a.ret_roots.len() != b.ret_roots.len() {
            return false;
        }
        for (p, q) in a.ret_roots.iter().zip(&b.ret_roots) {
            if !p.alts.same(&q.alts, CompareMode::Cycle)
                || p.writable != q.writable
                || p.byte_view != q.byte_view
                || p.fresh_view != q.fresh_view
                || p.set != q.set
            {
                return false;
            }
        }
        if a.shrink_externals != b.shrink_externals || a.shrink_params != b.shrink_params {
            return false;
        }
        let same_type = |tc: &mut Self, x: Option<TypeId>, y: Option<TypeId>| -> bool {
            match (x, y) {
                (Some(xt), Some(yt)) => tc.type_eq(xt, yt),
                (None, None) => true,
                _ => false,
            }
        };
        if a.grow_externals.len() != b.grow_externals.len() {
            return false;
        }
        for ((x_var, x_types), (y_var, y_types)) in a.grow_externals.iter().zip(&b.grow_externals) {
            if x_var != y_var || x_types.len() != y_types.len() {
                return false;
            }
            for (&xt, &yt) in x_types.iter().zip(y_types) {
                if !same_type(self, xt, yt) {
                    return false;
                }
            }
        }
        if a.grow_params.len() != b.grow_params.len() {
            return false;
        }
        for ((x_p, x_types), (y_p, y_types)) in a.grow_params.iter().zip(&b.grow_params) {
            if x_p != y_p || x_types.len() != y_types.len() {
                return false;
            }
            for (&xt, &yt) in x_types.iter().zip(y_types) {
                if !same_type(self, xt, yt) {
                    return false;
                }
            }
        }
        if a.rebound_optionals != b.rebound_optionals {
            return false;
        }
        if a.shrink_external_bounds.len() != b.shrink_external_bounds.len()
            || a.shrink_param_bounds.len() != b.shrink_param_bounds.len()
        {
            return false;
        }
        for (p, q) in a
            .shrink_external_bounds
            .iter()
            .zip(&b.shrink_external_bounds)
        {
            if p.key != q.key || p.balance != q.balance || !same_type(self, p.ty, q.ty) {
                return false;
            }
        }
        for (p, q) in a.shrink_param_bounds.iter().zip(&b.shrink_param_bounds) {
            if p.key != q.key || p.balance != q.balance || !same_type(self, p.ty, q.ty) {
                return false;
            }
        }
        if a.live_shrinks.len() != b.live_shrinks.len() {
            return false;
        }
        for (p, q) in a.live_shrinks.iter().zip(&b.live_shrinks) {
            if p.shrunk != q.shrunk
                || p.shrunk_exact != q.shrunk_exact
                || p.live != q.live
                || p.live_exact != q.live_exact
                || p.live_projected != q.live_projected
                || p.byte_view != q.byte_view
                || p.grow_only != q.grow_only
                || p.contents != q.contents
                || p.in_place != q.in_place
                || !same_type(self, p.bound, q.bound)
                || !same_type(self, p.pointee, q.pointee)
            {
                return false;
            }
        }
        if a.class_events.len() != b.class_events.len() {
            return false;
        }
        for (p, q) in a.class_events.iter().zip(&b.class_events) {
            if p.container != q.container
                || p.root != q.root
                || p.src != q.src
                || p.exact != q.exact
                || p.byte_view != q.byte_view
                || p.bound != q.bound
                || p.slot != q.slot
                || p.slice_ref != q.slice_ref
                || p.class_read != q.class_read
                || !same_type(self, p.pointee, q.pointee)
                || !same_type(self, p.reached, q.reached)
            {
                return false;
            }
        }
        true
    }
}
