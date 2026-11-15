use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::children;
use crate::diag::Line;
use crate::token::TType;

use super::state::*;
use crate::builtins::BuiltinKind;

pub const B_PRINT: i32 = BuiltinKind::Print as i32;
pub const B_STR: i32 = BuiltinKind::Str as i32;
pub const B_FORMAT: i32 = BuiltinKind::Format as i32;
pub const B_PUSH: i32 = BuiltinKind::Push as i32;
pub const B_APPEND: i32 = BuiltinKind::Append as i32;

impl<'a> TypeCheck<'a> {
    pub fn record_lit_adapt(&mut self, v: &Val, t: TypeId, at: Line) {
        if !self.litrecord {
            return;
        }
        let Some(vd) = v.unsized_param else {
            return;
        };
        let Some(spec) = self.ast.vardefs[vd].owner_spec else {
            return;
        };
        let params = self.ast.fnspecs[spec].params.clone();
        for (i, &p) in params.iter().enumerate() {
            if p != vd {
                continue;
            }
            let adapts = self.ast.fnspecs[spec].lit_adapts.clone();
            let mut exists = false;
            for la in &adapts {
                if la.param == i && la.ty.is_some_and(|lat| self.type_eq(lat, t)) {
                    exists = true;
                    break;
                }
            }
            if !exists {
                self.ast.fnspecs[spec].lit_adapts.push(LitAdapt {
                    param: i,
                    ty: Some(t),
                    at,
                });
            }
        }
    }

    pub fn note_lit_args(&mut self, spec: FnSpecId, argvals: &[Val], at: NodeId) {
        let lit_params = self.ast.fnspecs[spec].lit_params.clone();
        for li in lit_params {
            let av = &argvals[li];
            if av.ck != ConstKind::None {
                self.rely_on_named(av, at);
                self.litchecks.push(LitCheck {
                    spec,
                    param: li,
                    lit: av.clone(),
                    at,
                });
            } else if av.r#unsized
                && let Some(vd) = av.unsized_param
                && let Some(from_spec) = self.ast.vardefs[vd].owner_spec
            {
                let from_params = self.ast.fnspecs[from_spec].params.clone();
                for (i, &p) in from_params.iter().enumerate() {
                    if p == vd {
                        self.ast.fnspecs[from_spec].lit_flows.push(LitFlow {
                            param: i,
                            to: spec,
                            to_param: li,
                        });
                    }
                }
            }
        }
    }

    pub fn verify_literals(&mut self) {
        let checks = self.litchecks.clone();
        for lc in checks {
            self.check_item(|tc| {
                let mut seen = HashSet::new();
                let mut todo = vec![(lc.spec, lc.param)];
                while let Some((spec, param)) = todo.pop() {
                    if !seen.insert((spec, param)) { continue; }
                    let litadapts = tc.ast.fnspecs[spec].lit_adapts.clone();
                    for la in &litadapts {
                        if la.param != param || lc.lit.ck != ConstKind::Int { continue; }
                        let Some(la_ty) = la.ty else { continue; };
                        let int_storage = match &tc.ast.types[la_ty].kind {
                            TypeKind::PrimInt(is) => *is,
                            _ => continue,
                        };
                        if fits_int_storage(lc.lit.ival, lc.lit.uns, int_storage) { continue; }
                        let fn_name = &tc.ast.functions[tc.ast.fnspecs[lc.spec].sf].name;
                        let param_name = &tc.ast.functions[tc.ast.fnspecs[spec].sf].params[param].name;
                        let const_str = TypeCheck::const_str(&lc.lit);
                        let type_str = tc.type_str(la_ty);
                        let where_str = tc.where_line(la.at);
                        tc.error(lc.at, format!("argument {} of {fn_name}: constant {const_str} does not fit {type_str}, which parameter {param_name} takes at {where_str} (§7.7)", lc.param + 1));
                    }
                    let litflows = tc.ast.fnspecs[spec].lit_flows.clone();
                    for lf in &litflows {
                        if lf.param == param { todo.push((lf.to, lf.to_param)); }
                    }
                }
            });
        }
    }

    /// Whether function `f` is known to be in a recursive cycle (§7.8). A
    /// false answer is recorded: if `f` is found recursive later in this
    /// pass, whatever relied on it is checked again (typecheck_program).
    pub fn fn_is_rec(&self, f: FnId) -> bool {
        let sf = &self.ast.functions[f];
        if !sf.is_rec {
            sf.nonrec_read.set(true);
        }
        sf.is_rec
    }

    pub fn validate_cycle(&mut self, spec: FnSpecId, callnode: NodeId) {
        let sf = self.ast.fnspecs[spec].sf;
        self.ast.functions[sf].is_rec = true;
        let fi = self.frame_of_spec(Some(spec)).max(0) as usize;
        for i in fi..self.frames.len() {
            if self.frames[i].spec.is_none()
                || self.frames[i].sf.is_none()
                || self.frames[i].isfunval
            {
                continue;
            }
            let frame_sf = self.frames[i].sf.unwrap();
            self.ast.functions[frame_sf].is_rec = true;
            let params = self.ast.functions[frame_sf].params.clone();
            for p in &params {
                if p.ty.is_none() {
                    let name = &self.ast.functions[frame_sf].name;
                    self.error(callnode, format!("function {name} is in a recursive cycle and needs fully explicit parameter types"));
                }
            }
        }
        self.join_cycle(spec, callnode);
        self.ast.fnspecs[spec].rets_known = true;
    }

    pub fn cycle_head(&self, mut s: FnSpecId) -> FnSpecId {
        while let Some(link) = self.ast.fnspecs[s].cycle_link {
            s = link;
        }
        s
    }

    pub fn join_cycle(&mut self, spec: FnSpecId, callnode: NodeId) {
        let head = self.cycle_head(spec);
        let fi = self.frame_of_spec(Some(head)).max(0) as usize;
        let last = self.frames.len() - 1;
        for i in fi..=last {
            let mut cyclecall = self.ast.nodes[callnode].line;
            for j in (i + 1)..=last {
                if self.frames[j].callline.line > 0 && !self.is_region_fn(self.frames[j].sf) {
                    cyclecall = self.frames[j].callline;
                    break;
                }
            }
            self.frames[i].cyclecall = cyclecall;
            self.frames[i].cyclecalls += 1;
            let f_spec = match self.frames[i].spec {
                Some(s) if self.frames[i].sf.is_some() && !self.frames[i].isfunval => s,
                _ => continue,
            };
            self.ast.fnspecs[f_spec].in_cycle = true;
            let h = self.cycle_head(f_spec);
            if h != head {
                self.ast.fnspecs[h].cycle_link = Some(head);
                let members = std::mem::take(&mut self.ast.fnspecs[h].cycle_members);
                self.ast.fnspecs[head].cycle_members.extend(members);
            }
            if !self.ast.fnspecs[head].cycle_members.contains(&f_spec) {
                self.ast.fnspecs[head].cycle_members.push(f_spec);
            }
            if self.ast.fnspecs[f_spec].joined_at.line == 0 {
                self.ast.fnspecs[f_spec].joined_at = cyclecall;
            }
            self.no_inferred_ref_result(f_spec, cyclecall);
        }
        for i in fi..=last {
            // A `become` releases its frame's data-stack regions before
            // the call, so it is exempt (§7.8, §7.12).
            let out = if i < last {
                self.frames[i + 1].call
            } else {
                Some(callnode)
            };
            if out.is_some_and(|c| self.become_ops.contains(&c)) {
                continue;
            }
            let end = if i < last {
                self.frames[i + 1].varbase
            } else {
                self.vars.len()
            };
            let (start, cyclecall) = (self.frames[i].varbase, self.frames[i].cyclecall);
            let fn_name = self.frame_fn_name(self.outside_regions(i));
            for vi in start..end {
                let v = self.vars[vi];
                let ty = match self.ast.vardefs[v].ty {
                    Some(t) => t,
                    None => continue,
                };
                if !self.needs_cycle_stack(ty) {
                    continue;
                }
                let (v_name, v_line) = (&self.ast.vardefs[v].name, self.ast.vardefs[v].line);
                if self.ast.vardefs[v].is_param {
                    self.error_line(cyclecall, format!("{fn_name} calls into its recursive cycle while by-value non-fixed-size parameter {v_name} is in scope, as it is for the whole body (§7.8): take it by reference or as a slice"));
                }
                let where_str = self.where_line(v_line);
                self.error_line(cyclecall, format!("{fn_name} calls into its recursive cycle while non-fixed-size local {v_name} (declared at {where_str}) is in scope (§7.8): end its scope before the call"));
            }
        }
        for i in fi..=last {
            self.cycle_call_temps(i, callnode);
        }
        self.cycle_call_result(spec, callnode);
    }

    pub fn note_temp(&mut self, n: NodeId, v: &Val, cyclecalls: i32) {
        let nonfixed = v.ty.is_some_and(|t| self.needs_cycle_stack(t));
        self.ast.nodes[n].nf_temp = nonfixed && !v.lvalue && !v.pointee;
        let fi = self.frames.len() - 1;
        if self.frames[fi].cyclecalls == cyclecalls {
            return;
        }
        if let NodeKind::Call { .. } = &self.ast.nodes[n].kind {
            let has_fvbody = self.ast.nodes[n]
                .call_info
                .as_ref()
                .is_some_and(|c| c.fv_body.is_some());
            if has_fvbody && nonfixed {
                let path = self.state_of(fi).nodepath.clone();
                if let Some(last_e) = path.last() {
                    let k = path.len() - 1;
                    if last_e.node == n && !self.built_in_place_frame(fi, k, &[v.ty.unwrap()]) {
                        let fn_name = self.frame_fn_name(fi);
                        self.error(n, format!("{fn_name} calls into its recursive cycle inside the block it calls here, whose non-fixed-size value would land in a temporary, holding a data stack across the call (§7.8): return it as the whole result, or take an output buffer by reference and build into it in place"));
                    }
                }
                return;
            }
        }
        let where_str = match &self.ast.nodes[n].kind {
            NodeKind::Call { .. } => {
                let builtin = self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .map_or(-1, |c| c.builtin);
                // Only an interpolated literal builds text; a plain argument
                // of print is a value passed through (§7.8).
                let name = if builtin == B_PRINT { "print" } else { "str" };
                if (builtin == B_PRINT || builtin == B_STR) && self.render_name(n, name) != name {
                    Some("an interpolated literal, whose text")
                } else {
                    None
                }
            }
            NodeKind::ArrayLit { .. } if nonfixed => Some("a non-fixed-size array literal, which"),
            NodeKind::StructLit { .. } if nonfixed => {
                Some("a non-fixed-size struct literal, which")
            }
            _ => None,
        };
        let Some(where_msg) = where_str else {
            return;
        };
        let cyclecall = self.frames[fi].cyclecall;
        let fn_name = self.frame_fn_name(fi);
        self.error_line(cyclecall, format!("{fn_name} calls into its recursive cycle inside {where_msg} is under construction (§7.8): a value under construction holds a data stack across the call; make the call in a statement of its own first, or take an output buffer by reference and build into it in place"));
    }

    pub fn find_temp(&mut self, n: NodeId, self_node: bool) -> Option<NodeId> {
        if self_node && (self.ast.nodes[n].nf_temp || self.nonfixed_copy(n)) {
            return Some(n);
        }
        match self.ast.nodes[n].kind.clone() {
            NodeKind::IfExpr { cond, .. } => self.find_temp(cond, true),
            NodeKind::MatchExpr { scrutinee, .. } => self.find_temp(scrutinee, true),
            NodeKind::Block { .. }
            | NodeKind::EarlyBlock(_)
            | NodeKind::LoopExpr { .. }
            | NodeKind::While { .. }
            | NodeKind::ForLoop { .. }
            | NodeKind::FunVal { .. }
            | NodeKind::InlineBlock { .. } => None,
            NodeKind::Binary { op, lhs, .. } if op == TType::AndAnd || op == TType::OrOr => {
                self.find_temp(lhs, true)
            }
            _ => {
                let mut chs = Vec::new();
                children(self.ast, n, |ch| chs.push(ch));
                for ch in chs {
                    if let Some(found) = self.find_temp(ch, true) {
                        return Some(found);
                    }
                }
                None
            }
        }
    }

    pub fn cycle_call_temps(&mut self, fi: usize, callnode: NodeId) {
        let path = self.state_of(fi).nodepath.clone();
        for k in 0..path.len() {
            let e = path[k];
            if e.frame != fi {
                continue;
            }
            let n = e.node;
            let inplace = |tc: &TypeCheck, at: i32| -> bool {
                match &tc.ast.nodes[n].kind {
                    NodeKind::Return { .. } | NodeKind::VarDecl { .. } => true,
                    NodeKind::Assign { op, .. } => at == 1 && *op == TType::Assign,
                    NodeKind::Call { .. } => {
                        let ci = tc.ast.nodes[n].call_info.as_ref();
                        let builtin = ci.map_or(-1, |c| c.builtin);
                        (builtin == B_PUSH || builtin == B_APPEND) && at == 1
                    }
                    _ => false,
                }
            };
            let mut t = None;
            let mut direct = false;
            let mut op_idx = 0;
            self.for_operands(n, |tc, ch, _kind, _rend| {
                let at = op_idx;
                op_idx += 1;
                if t.is_some() || at >= e.pos as i32 {
                    return;
                }
                let is_inp = inplace(tc, at);
                let temp = tc.find_temp(ch, !is_inp);
                if temp.is_some() {
                    t = temp;
                    direct = temp == Some(ch) && n == callnode;
                }
            });
            if t.is_none() && k + 1 < path.len() {
                let next = path[k + 1].node;
                match &self.ast.nodes[n].kind {
                    NodeKind::IfExpr { cond, .. } => {
                        if next != *cond {
                            t = self.find_temp(*cond, true);
                        }
                    }
                    NodeKind::MatchExpr { scrutinee, .. } => {
                        if next != *scrutinee {
                            t = self.find_temp(*scrutinee, true);
                        }
                    }
                    NodeKind::While { cond, .. } => {
                        if next != *cond {
                            t = self.find_temp(*cond, true);
                        }
                    }
                    NodeKind::ForLoop { iter, .. } => {
                        let is_range = if let NodeKind::RangeExpr { lo, hi, .. } =
                            &self.ast.nodes[*iter].kind
                        {
                            next == *lo || next == *hi
                        } else {
                            false
                        };
                        if next != *iter && !is_range {
                            t = self.find_temp(*iter, true);
                        }
                    }
                    _ => {}
                }
            }
            let Some(t_node) = t else {
                continue;
            };
            let (cyclecall, fn_name, expr_str) = (
                self.frames[fi].cyclecall,
                self.frame_fn_name(fi),
                self.expr_str(t_node),
            );
            if direct {
                self.error_line(cyclecall, format!("{fn_name} calls into its recursive cycle with the non-fixed-size temporary {expr_str} as an argument (§7.8): pass it in from outside the cycle"));
            }
            let where_str = self.where_line(self.ast.nodes[t_node].line);
            self.error_line(cyclecall, format!("{fn_name} calls into its recursive cycle while the non-fixed-size temporary {expr_str} (evaluated at {where_str}) is live (§7.8): a temporary lives to the end of its statement, so build it in a statement before the call, or pass it in from outside the cycle"));
        }
    }

    pub fn cycle_call_result(&mut self, spec: FnSpecId, callnode: NodeId) {
        let last = self.frames.len() - 1;
        let head = self.cycle_head(spec);
        let fi = self.frame_of_spec(Some(head)).max(0) as usize;
        for i in fi..=last {
            if self.frames[i].spec.is_none() {
                continue;
            }
            let callee = if i == last {
                spec
            } else {
                match self.frames[i + 1].spec {
                    Some(s) if self.frames[i + 1].sf.is_some() && !self.frames[i + 1].isfunval => s,
                    _ => continue,
                }
            };
            let rets = self.ast.fnspecs[callee].rets.clone();
            if !rets.iter().any(|&rt| self.class_of(rt) != SizeClass::Fixed) {
                continue;
            }
            let path = self.state_of(i).nodepath.clone();
            let mut k = path.len() as isize - 1;
            while k >= 0 {
                let ku = k as usize;
                if path[ku].frame == i
                    && matches!(self.ast.nodes[path[ku].node].kind, NodeKind::Call { .. })
                {
                    break;
                }
                k -= 1;
            }
            if k < 0 || (i == last && path[k as usize].node != callnode) {
                continue;
            }
            let ku = k as usize;
            if self.built_in_place_frame(i, ku, &rets) {
                continue;
            }
            let fn_name = self.frame_fn_name(i);
            let callee_name = &self.ast.functions[self.ast.fnspecs[callee].sf].name;
            self.error(path[ku].node, format!("{fn_name} calls into its recursive cycle through {callee_name}, whose non-fixed-size result would land in a temporary here, holding a data stack across the call (§7.8): return it as the whole result, or take an output buffer by reference and build into it in place"));
        }
    }

    pub fn built_in_place_frame(&mut self, fi: usize, k: usize, rets: &[TypeId]) -> bool {
        let path = self.state_of(fi).nodepath.clone();
        let mut exiting = false;
        if k > 0 {
            let mut idx = k - 1;
            loop {
                let (parent, child) = (path[idx].node, path[idx + 1].node);
                if path[idx].frame != fi {
                    let tail_match = if let NodeKind::Call { .. } = &self.ast.nodes[parent].kind {
                        self.ast.nodes[parent]
                            .call_info
                            .as_ref()
                            .and_then(|ci| ci.fv_body)
                            .is_some_and(|b| self.ast.tail_of(b) == Some(child))
                    } else {
                        false
                    };
                    return !exiting && self.frames[fi].tailvalue && tail_match;
                }
                if exiting {
                    match &self.ast.nodes[parent].kind {
                        NodeKind::LoopExpr { .. } | NodeKind::EarlyBlock(_) => {
                            exiting = false;
                        }
                        NodeKind::While { .. } | NodeKind::ForLoop { .. } => return false,
                        _ => {}
                    }
                    if idx == 0 {
                        break;
                    }
                    idx -= 1;
                    continue;
                }
                match &self.ast.nodes[parent].kind {
                    NodeKind::Break(_) => exiting = true,
                    NodeKind::Block { .. } => {
                        if self.ast.tail_of(parent) != Some(child) {
                            return false;
                        }
                    }
                    // A branch's or block's value is its tail; a statement's
                    // value, and a loop body's, is discarded (§6.4).
                    NodeKind::IfExpr { then_b, else_b, .. } => {
                        if !self.ends_in(*then_b, child)
                            && !else_b.is_some_and(|e| self.ends_in(e, child))
                        {
                            return false;
                        }
                    }
                    NodeKind::MatchExpr { arms, .. } => {
                        if !arms.iter().any(|a| {
                            [a.body, a.expansion]
                                .into_iter()
                                .flatten()
                                .any(|b| self.ends_in(b, child))
                        }) {
                            return false;
                        }
                    }
                    NodeKind::EarlyBlock(body) => {
                        if !self.ends_in(*body, child) {
                            return false;
                        }
                    }
                    NodeKind::LoopExpr { .. } => return false,
                    NodeKind::Return { vals, .. } => {
                        let at = vals.iter().position(|&v| v == child).unwrap_or(vals.len());
                        return self.returned_target(
                            self.ast.nodes[parent].target_spec,
                            at,
                            vals.len(),
                            rets,
                        );
                    }
                    NodeKind::Call { .. } => {
                        let builtin = self.ast.nodes[parent]
                            .call_info
                            .as_ref()
                            .map_or(-1, |c| c.builtin);
                        let is_push = builtin == B_PUSH || builtin == B_APPEND;
                        let op_idx = self.operand_index(parent, child, -1);
                        return is_push && op_idx == 1;
                    }
                    NodeKind::VarDecl { .. } => return true,
                    _ => return false,
                }
                if idx == 0 {
                    break;
                }
                idx -= 1;
            }
        }
        if self.frames[fi].isfunval {
            return false;
        }
        let Some(spec) = self.frames[fi].spec else {
            return false;
        };
        let Some(body) = self.ast.fnspecs[spec].body else {
            return false;
        };
        if exiting || path.is_empty() {
            return false;
        }
        if self.ast.tail_of(body) == Some(path[0].node) {
            self.returned_target(Some(spec), 0, 1, rets)
        } else {
            false
        }
    }

    /// Whether `n` is `b` or the tail value `b` ends in.
    fn ends_in(&self, b: NodeId, n: NodeId) -> bool {
        let mut t = b;
        loop {
            if t == n {
                return true;
            }
            match self.ast.tail_of(t) {
                Some(x) => t = x,
                None => return false,
            }
        }
    }

    pub fn no_inferred_ref_result(&mut self, spec: FnSpecId, at: Line) {
        let sf = self.ast.fnspecs[spec].sf;
        if self.ast.functions[sf].has_rets || self.is_region_fn(Some(sf)) {
            return;
        }
        let rets = self.ast.fnspecs[spec].rets.clone();
        let name = self.ast.functions[sf].name.clone();
        if rets.iter().any(|&rt| self.ast.types[rt].is_plain_ref()) {
            self.error_line(at, format!("function {name} is in a recursive cycle and returns a reference, which needs an explicit result type (§7.8)"));
        } else if rets.iter().any(|&rt| !self.unit_like(rt)) {
            self.error_line(at, format!("function {name} is in a recursive cycle and needs an explicit result type (§7.8)"));
        }
    }

    pub fn frame_fn_name(&self, fi: usize) -> String {
        for idx in (0..=fi).rev() {
            if let Some(sf) = self.frames[idx].sf {
                return self.ast.functions[sf].name.clone();
            }
        }
        "global initialization".to_string()
    }

    /// Whether a result type carries no value: none, or the unit type.
    fn unit_like(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Void => true,
            TypeKind::Struct { st, .. } => self.ast.structs[*st].qname == "platform::Unit",
            _ => false,
        }
    }

    /// A `copy(x)` of a non-fixed `x`: a fresh temporary, whatever its
    /// destination views it as.
    fn nonfixed_copy(&mut self, n: NodeId) -> bool {
        let NodeKind::Call { args, .. } = &self.ast.nodes[n].kind else {
            return false;
        };
        let Some(&a) = args.first() else {
            return false;
        };
        let is_copy = self.ast.nodes[n]
            .call_info
            .as_ref()
            .is_some_and(|c| c.builtin == crate::builtins::BuiltinKind::Copy as i32);
        let Some(t) = self.ast.nodes[a].expr_type else {
            return false;
        };
        let t = match self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => t,
        };
        is_copy && self.needs_cycle_stack(t)
    }
}

pub fn premark_recursive_fns(ast: &mut Ast, known: &mut [bool]) {
    let n = ast.functions.len();
    let mut by_ns: std::collections::HashMap<(String, String), Vec<FnId>> = Default::default();
    let mut eligible = vec![false; n];
    for (id, f) in ast.functions.iter().enumerate() {
        eligible[id] = (!f.is_nested || f.name.contains("__with"))
            && !f.is_extern
            && !f.broken_sig
            && !f.is_spec
            && !f.is_property
            && f.body.is_some()
            && f.params.iter().all(|p| p.ty.is_some());
        if eligible[id] {
            by_ns
                .entry((f.ns.clone(), f.name.clone()))
                .or_default()
                .push(id);
            if f.name.contains("__with") && !f.ns.is_empty() {
                by_ns
                    .entry((String::new(), f.name.clone()))
                    .or_default()
                    .push(id);
            }
        }
    }
    fn walk(
        ast: &Ast,
        node: NodeId,
        caller: FnId,
        cns: &str,
        by_ns: &std::collections::HashMap<(String, String), Vec<FnId>>,
        shad: &mut HashSet<String>,
        edges: &mut (Vec<Vec<FnId>>, Vec<Vec<FnId>>),
    ) {
        if node == 0 || matches!(ast.nodes[node].kind, NodeKind::FnDecl(_)) {
            return;
        }
        match &ast.nodes[node].kind {
            NodeKind::FunVal { params, .. } => shad.extend(params.iter().map(|p| p.name.clone())),
            NodeKind::VarDecl { names, .. } => shad.extend(names.iter().cloned()),
            NodeKind::Call {
                callee,
                args,
                trailing,
                ..
            } => {
                if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind
                    && (!ns.is_empty() || !shad.contains(name))
                {
                    let has_fv = trailing.is_some()
                        || args
                            .iter()
                            .any(|&a| matches!(ast.nodes[a].kind, NodeKind::FunVal { .. }));
                    let tns = if ns.is_empty() { cns } else { ns.as_str() };
                    let targets = by_ns.get(&(tns.to_string(), name.clone())).or_else(|| {
                        name.contains("__with")
                            .then(|| by_ns.get(&(String::new(), name.clone())))
                            .flatten()
                    });
                    let mut ft = None;
                    for &t in targets.into_iter().flatten() {
                        if !edges.0[caller].contains(&t) {
                            edges.0[caller].push(t);
                        }
                        if has_fv && *ft.get_or_insert(t) != t && !edges.1[ft.unwrap()].contains(&t)
                        {
                            edges.1[ft.unwrap()].push(t);
                        }
                    }
                    if let Some(ft) = ft {
                        for &s in trailing.iter().chain(args.iter()) {
                            if Some(s) == *trailing
                                || matches!(ast.nodes[s].kind, NodeKind::FunVal { .. })
                            {
                                walk(ast, s, ft, cns, by_ns, shad, edges);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        children(ast, node, |ch| {
            walk(ast, ch, caller, cns, by_ns, shad, edges)
        });
    }
    let mut edges = (vec![Vec::new(); n], vec![Vec::new(); n]);
    for id in (0..n).filter(|&id| eligible[id]) {
        let f = &ast.functions[id];
        let mut s: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
        walk(ast, f.body.unwrap(), id, &f.ns, &by_ns, &mut s, &mut edges);
    }
    let (mut adj, sib) = edges;
    for id in 0..n {
        let callees = adj[id].clone();
        for &t in &sib[id] {
            for &c in &callees {
                if !adj[t].contains(&c) {
                    adj[t].push(c);
                }
            }
        }
    }
    let (mut reach, mut stack) = (vec![false; n], Vec::new());
    for start in (0..n).filter(|&s| eligible[s] && !adj[s].is_empty()) {
        reach.fill(false);
        stack.clear();
        for &next in &adj[start] {
            if !std::mem::replace(&mut reach[next], true) {
                stack.push(next);
            }
        }
        while let Some(u) = stack.pop() {
            if u == start {
                ast.functions[start].is_rec = true;
                known[start] = true;
                break;
            }
            for &v in &adj[u] {
                if !std::mem::replace(&mut reach[v], true) {
                    stack.push(v);
                }
            }
        }
    }
}
