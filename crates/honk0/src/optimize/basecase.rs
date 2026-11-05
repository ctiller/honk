use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::{count_nodes, run_children};
use crate::optimize::state::*;
use crate::token::{ArrayKind, IntStorage, TType};

impl<'a> Optimizer<'a> {
    pub fn fixed_type(&self, ty: TypeId) -> bool {
        match &self.ast.types[ty].kind {
            TypeKind::PrimInt(storage) => *storage != IntStorage::Varint,
            TypeKind::Ref { len_storage, .. } => *len_storage != Some(IntStorage::Varint),
            TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::Slice { .. } => true,
            TypeKind::Struct { inst, .. } => {
                inst.is_some_and(|i| self.ast.structinsts[i].sclass == SizeClass::Fixed)
            }
            TypeKind::Enum { varmode, .. } => !*varmode,
            TypeKind::Array { akind, .. } => *akind == ArrayKind::Fixed,
            _ => false,
        }
    }

    pub fn self_calls(&self, n: NodeId, sp: FnSpecId) -> i32 {
        let mut k = 0;
        let node = &self.ast.nodes[n];
        if let NodeKind::Call { callee, .. } = &node.kind
            && let Some(info) = &node.call_info
            && info.spec == Some(sp)
            && info.builtin < 0
            && info.dispatch.is_empty()
        {
            let callee_kind = &self.ast.nodes[*callee].kind;
            if matches!(callee_kind, NodeKind::Ident { .. } | NodeKind::Dot { .. }) {
                k += 1;
            }
        }
        run_children(self.ast, n, |ch| {
            k += self.self_calls(ch, sp);
        });
        k
    }

    pub fn calls_self(&self, n: NodeId, sp: FnSpecId) -> bool {
        self.self_calls(n, sp) > 0
    }

    pub fn reads_written_ref_or_slice(&self, n: NodeId) -> bool {
        let node = &self.ast.nodes[n];
        if let NodeKind::Ident { .. } = &node.kind
            && let Some(v) = node.vdef
            && let Some(ty) = self.ast.vardefs[v].ty
            && matches!(
                self.ast.types[ty].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            )
            && let Some(fact) = self.facts.get(&v)
            && fact.writes > 0
        {
            return true;
        }
        let mut reads = false;
        run_children(self.ast, n, |ch| {
            if !reads && self.reads_written_ref_or_slice(ch) {
                reads = true;
            }
        });
        reads
    }

    pub fn guard_cond_ok(&self, n: NodeId, sp: FnSpecId) -> bool {
        let node = &self.ast.nodes[n];
        match &node.kind {
            NodeKind::IntLit { .. }
            | NodeKind::FltLit { .. }
            | NodeKind::BoolLit(_)
            | NodeKind::NullLit => true,
            NodeKind::Ident { .. } => {
                let Some(v) = node.vdef else {
                    return false;
                };
                let vdef = &self.ast.vardefs[v];
                if !vdef.is_param || vdef.owner_spec != Some(sp) {
                    return false;
                }
                Optimizer::unwritten(self.ast, &self.facts, v)
            }
            NodeKind::Unary { op, expr } => *op == TType::Not && self.guard_cond_ok(*expr, sp),
            NodeKind::Binary {
                op:
                    TType::Eq
                    | TType::Neq
                    | TType::Lt
                    | TType::Gt
                    | TType::LtEq
                    | TType::GtEq
                    | TType::AndAnd
                    | TType::OrOr,
                lhs,
                rhs,
            } => self.guard_cond_ok(*lhs, sp) && self.guard_cond_ok(*rhs, sp),
            _ => false,
        }
    }

    pub fn base_ok(&self, n: NodeId, bound: &mut HashSet<VarDefId>, pure: bool) -> bool {
        let node = &self.ast.nodes[n];
        if let NodeKind::Ident { .. } = &node.kind {
            if let Some(v) = node.vdef {
                let vdef = &self.ast.vardefs[v];
                if !vdef.is_global && vdef.owner_spec == self.cur_spec {
                    return vdef.is_param || bound.contains(&v);
                }
            }
            return true;
        }
        if pure
            && !matches!(
                &node.kind,
                NodeKind::IntLit { .. }
                    | NodeKind::FltLit { .. }
                    | NodeKind::BoolLit(_)
                    | NodeKind::StrLit { .. }
                    | NodeKind::NullLit
                    | NodeKind::Unary { .. }
                    | NodeKind::Binary { .. }
                    | NodeKind::Dot { .. }
                    | NodeKind::AsCast { .. }
                    | NodeKind::Index { .. }
                    | NodeKind::SliceExpr { .. }
            )
        {
            return false;
        }
        if matches!(
            &node.kind,
            NodeKind::InlineBlock { .. }
                | NodeKind::Break(_)
                | NodeKind::Continue
                | NodeKind::Return { .. }
                | NodeKind::FnDecl(_)
                | NodeKind::FunVal { .. }
                | NodeKind::Defer(_)
        ) {
            return false;
        }
        if let NodeKind::VarDecl { .. } = &node.kind {
            for &d in &node.defs {
                bound.insert(d);
            }
        }
        if let NodeKind::ForLoop { .. } = &node.kind {
            if let Some(v) = node.vdef {
                bound.insert(v);
            }
            if let Some(idx) = node.idx_def {
                bound.insert(idx);
            }
        }
        if let NodeKind::MatchExpr { arms, .. } = &node.kind {
            for arm in arms {
                if let Some(b) = arm.binder {
                    bound.insert(b);
                }
            }
        }
        if let NodeKind::Call { .. } = &node.kind {
            let bad = |k_opt: Option<FnSpecId>| -> bool {
                let Some(k) = k_opt else {
                    return false;
                };
                let spec = &self.ast.fnspecs[k];
                let sf = &self.ast.functions[spec.sf];
                spec.in_cycle
                    || sf.is_rec
                    || self.cur_spec.is_some_and(|cur| spec.needs.contains(&cur))
                    || !spec.env_reads.is_empty()
            };
            if let Some(info) = &node.call_info {
                if bad(info.spec) {
                    return false;
                }
                for &d in &info.dispatch {
                    if bad(Some(d)) {
                        return false;
                    }
                }
                for &p in &info.fv_params {
                    bound.insert(p);
                }
            }
        }
        let mut ok = true;
        run_children(self.ast, n, |ch| {
            if ok && !self.base_ok(ch, bound, pure) {
                ok = false;
            }
        });
        ok
    }

    pub fn size_ok(&self, sp: FnSpecId, sz: i32) -> bool {
        let Some(body) = self.ast.fnspecs[sp].body else {
            return false;
        };
        let sites = self.self_calls(body, sp);
        sites > 0 && (sz < self.nc || sz * sites < self.ncu)
    }

    pub fn setup_leading(&mut self, sp: FnSpecId) -> bool {
        let Some(body_id) = self.ast.fnspecs[sp].body else {
            return false;
        };
        let (stmts, tail) = match &self.ast.nodes[body_id].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return false,
        };
        let target_node = if stmts.is_empty() {
            let Some(t) = tail else {
                return false;
            };
            t
        } else {
            stmts[0]
        };
        let (cond, then_b, else_b) = match &self.ast.nodes[target_node].kind {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => (*cond, *then_b, *else_b),
            _ => return false,
        };
        let neg = else_b.is_some();
        let arm_node = if let Some(e) = else_b { e } else { then_b };
        let (arm_stmts, arm_tail) = match &self.ast.nodes[arm_node].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return false,
        };
        if arm_tail.is_some() || arm_stmts.len() != 1 {
            return false;
        }
        let (r_target, r_from, r_vals) = match &self.ast.nodes[arm_stmts[0]].kind {
            NodeKind::Return { vals, from, .. } => (
                self.ast.nodes[arm_stmts[0]].target,
                from.clone(),
                vals.clone(),
            ),
            _ => return false,
        };
        let sf = self.ast.fnspecs[sp].sf;
        if r_target != Some(sf) || !r_from.is_empty() {
            return false;
        }
        let rets_len = self.ast.fnspecs[sp].rets.len();
        if r_vals.len() > 1 || r_vals.len() != rets_len {
            return false;
        }
        let expr = r_vals.first().copied();
        let mut bound = HashSet::new();
        if !self.base_ok(cond, &mut bound, true) {
            return false;
        }
        if let Some(e) = expr
            && !self.base_ok(e, &mut bound, false)
        {
            return false;
        }
        let sz = count_nodes(self.ast, cond) as i32
            + expr.map_or(0, |e| count_nodes(self.ast, e) as i32);
        if !self.size_ok(sp, sz) {
            return false;
        }
        let mut inl = Inliner::new(sp, Some(sp));
        let params = self.ast.fnspecs[sp].params.clone();
        for &pv in &params {
            inl.vmap.insert(pv, pv);
        }
        let base_cond = inl.cp(self, cond);
        let base_expr = expr.map(|e| inl.cp(self, e));
        self.base_case.base_cond = Some(base_cond);
        self.base_case.base_expr = base_expr;
        self.base_case.base_not = neg;
        self.base_case.base_spec = Some(sp);
        true
    }

    pub fn setup_guarded(&mut self, sp: FnSpecId) {
        let Some(body_id) = self.ast.fnspecs[sp].body else {
            return;
        };
        let sites = self.self_calls(body_id, sp);
        if sites == 0 {
            return;
        }
        let (stmts, tail) = match &self.ast.nodes[body_id].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return,
        };
        let mut all = stmts;
        if let Some(t) = tail {
            all.push(t);
        }
        let mut k = 0;
        let mut found_ife = None;
        while k < all.len() {
            if let NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } = self.ast.nodes[all[k]].kind
                && self.self_calls(then_b, sp) == sites
            {
                found_ife = Some((cond, then_b, else_b));
                break;
            }
            if self.self_calls(all[k], sp) > 0 {
                return;
            }
            k += 1;
        }
        let Some((ife_cond, _ife_then, ife_else)) = found_ife else {
            return;
        };
        if ife_else.is_some() || !self.guard_cond_ok(ife_cond, sp) {
            return;
        }
        let pre: Vec<NodeId> = all[..k].to_vec();
        let mut post: Vec<NodeId> = all[k + 1..].to_vec();
        let mut expr: Option<NodeId> = None;
        let rets_len = self.ast.fnspecs[sp].rets.len();
        if !post.is_empty() && Some(post[post.len() - 1]) == tail {
            if rets_len != 1 {
                return;
            }
            expr = post.pop();
        } else if let Some(&last_node) = post.last() {
            if let NodeKind::Return { vals, from, .. } = &self.ast.nodes[last_node].kind {
                let r_target = self.ast.nodes[last_node].target;
                let sf = self.ast.fnspecs[sp].sf;
                if r_target != Some(sf)
                    || !from.is_empty()
                    || vals.len() > 1
                    || vals.len() != rets_len
                {
                    return;
                }
                expr = vals.first().copied();
                post.pop();
            } else if rets_len != 0 {
                return;
            }
        } else if rets_len != 0 {
            return;
        }

        let mut bound = HashSet::new();
        let mut sz = count_nodes(self.ast, ife_cond) as i32
            + expr.map_or(0, |e| count_nodes(self.ast, e) as i32);
        for part in [&pre, &post] {
            for &st in part {
                if !self.base_ok(st, &mut bound, false) {
                    return;
                }
                sz += count_nodes(self.ast, st) as i32;
            }
        }
        if let Some(e) = expr
            && !self.base_ok(e, &mut bound, false)
        {
            return;
        }
        if !self.size_ok(sp, sz) {
            return;
        }

        let mut inl = Inliner::new(sp, Some(sp));
        let params = self.ast.fnspecs[sp].params.clone();
        for &pv in &params {
            inl.vmap.insert(pv, pv);
        }
        let base_cond = inl.cp(self, ife_cond);
        let mut base_stmts = Vec::new();
        for part in [&pre, &post] {
            for &st in part {
                base_stmts.push(inl.cp(self, st));
            }
        }
        let base_expr = expr.map(|e| inl.cp(self, e));
        self.base_case.base_cond = Some(base_cond);
        self.base_case.base_stmts = base_stmts;
        self.base_case.base_expr = base_expr;
        self.base_case.guarded = true;
        self.base_case.base_spec = Some(sp);
    }

    pub fn setup_base_case(&mut self, sp: FnSpecId) {
        self.base_case = BaseCaseState::default();
        if !self.can_inline {
            return;
        }
        let sf = self.ast.fnspecs[sp].sf;
        if !self.ast.functions[sf].is_rec || self.ast.fnspecs[sp].body.is_none() {
            return;
        }
        let params = self.ast.fnspecs[sp].params.clone();
        for &pv in &params {
            if let Some(ty) = self.ast.vardefs[pv].ty {
                if !self.fixed_type(ty) {
                    return;
                }
            } else {
                return;
            }
        }
        if !self.setup_leading(sp) {
            self.setup_guarded(sp);
        }
    }

    pub fn try_base_case(&mut self, c: NodeId) -> Option<NodeId> {
        let base_spec = self.base_case.base_spec?;
        if Some(base_spec) != self.cur_spec {
            return None;
        }
        let (callee, c_line, c_expr_type) = match &self.ast.nodes[c].kind {
            NodeKind::Call { callee, .. } => {
                (*callee, self.ast.nodes[c].line, self.ast.nodes[c].expr_type)
            }
            _ => return None,
        };
        let info = self.ast.nodes[c].call_info.as_ref()?;
        if info.spec != Some(base_spec) || info.builtin >= 0 || !info.dispatch.is_empty() {
            return None;
        }
        if !matches!(
            &self.ast.nodes[callee].kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. }
        ) {
            return None;
        }
        let k_spec = base_spec;
        let argnodes = self.ast.value_arg_nodes(c);
        let k_params = self.ast.fnspecs[k_spec].params.clone();
        if argnodes.len() != k_params.len() {
            return None;
        }
        let k_rets = self.ast.fnspecs[k_spec].rets.clone();
        if let Some(et) = c_expr_type
            && matches!(self.ast.types[et].kind, TypeKind::Slice { .. })
            && k_rets.len() == 1
            && matches!(self.ast.types[k_rets[0]].kind, TypeKind::Array { .. })
        {
            return None;
        }

        let mut inl = Inliner::new(k_spec, self.cur_spec);
        inl.at_call_site(self, c);
        let mut decls = Vec::new();
        for (i, &pv) in k_params.iter().enumerate() {
            let vd_opt = inl.bind_arg(self, pv, argnodes[i], c_line);
            if let Some(vd) = vd_opt {
                self.ast.nodes[vd].inline_arg = true;
                decls.push(vd);
                let def = self.ast.nodes[vd].defs[0];
                let name = self.ast.vardefs[pv].name.clone();
                let ty = self.ast.vardefs[pv].ty;
                let id = self.ast.new_node(
                    NodeKind::Ident {
                        name,
                        ns: String::new(),
                    },
                    c_line,
                );
                self.ast.nodes[id].vdef = Some(def);
                self.ast.nodes[id].expr_type = ty;
                self.ast.set_arg_node(c, i, id);
            }
        }

        let vt = c_expr_type.unwrap_or(self.ast.void_type);
        let base_cond = self.base_case.base_cond?;
        let cp_cond = inl.cp(self, base_cond);
        let cond = self.opt(cp_cond);

        let make_arm = |ast: &mut Ast, v: Option<NodeId>| -> NodeId {
            let b = ast.new_node(
                NodeKind::Block {
                    stmts: Vec::new(),
                    tail: v,
                    broken_at: 0,
                },
                c_line,
            );
            ast.nodes[b].expr_type = Some(vt);
            b
        };

        let ife = if self.base_case.guarded {
            let leaf = make_arm(self.ast, None);
            let mut leaf_stmts = Vec::new();
            let base_stmts = self.base_case.base_stmts.clone();
            for st in base_stmts {
                leaf_stmts.push(inl.cp(self, st));
            }
            if let Some(expr) = self.base_case.base_expr {
                let cp_expr = inl.cp(self, expr);
                if let NodeKind::Block { tail, .. } = &mut self.ast.nodes[leaf].kind {
                    *tail = Some(cp_expr);
                }
            }
            if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[leaf].kind {
                *stmts = leaf_stmts;
            }
            let around = if decls.is_empty() { 0 } else { 1 };
            self.depth += around;
            self.opt_block(leaf);
            self.depth -= around;
            let arm_c = make_arm(self.ast, Some(c));
            self.ast.new_node(
                NodeKind::IfExpr {
                    cond,
                    then_b: arm_c,
                    else_b: Some(leaf),
                },
                c_line,
            )
        } else {
            let around = if decls.is_empty() { 1 } else { 2 };
            self.depth += around;
            let val = if let Some(expr) = self.base_case.base_expr {
                let cp_expr = inl.cp(self, expr);
                Some(self.opt(cp_expr))
            } else {
                None
            };
            self.depth -= around;
            let (then_val, else_val) = if self.base_case.base_not {
                (Some(c), val)
            } else {
                (val, Some(c))
            };
            let then_b = make_arm(self.ast, then_val);
            let else_b = make_arm(self.ast, else_val);
            self.ast.new_node(
                NodeKind::IfExpr {
                    cond,
                    then_b,
                    else_b: Some(else_b),
                },
                c_line,
            )
        };

        self.ast.nodes[ife].expr_type = Some(vt);
        self.base_cases += 1;
        if decls.is_empty() {
            Some(ife)
        } else {
            let blk = self.ast.new_node(
                NodeKind::Block {
                    stmts: decls,
                    tail: Some(ife),
                    broken_at: 0,
                },
                c_line,
            );
            self.ast.nodes[blk].expr_type = Some(vt);
            Some(blk)
        }
    }
}
