use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::run_children;
use crate::optimize::state::*;
use crate::token::TType;

impl<'a> Optimizer<'a> {
    pub fn root_var(ast: &Ast, mut n: NodeId) -> Option<VarDefId> {
        loop {
            let node = &ast.nodes[n];
            match &node.kind {
                NodeKind::Ident { .. } => return node.vdef,
                NodeKind::Index { obj, .. } => n = *obj,
                NodeKind::Dot { obj, .. } if node.is_field() => n = *obj,
                NodeKind::SliceExpr { obj, .. } => n = *obj,
                _ => return None,
            }
        }
    }

    pub fn reads(ast: &Ast, n: NodeId, vars: &HashSet<VarDefId>) -> bool {
        let node = &ast.nodes[n];
        if let NodeKind::Ident { .. } = &node.kind
            && let Some(v) = node.vdef
            && vars.contains(&v)
        {
            return true;
        }
        let mut found = false;
        run_children(ast, n, |ch| {
            if !found && Self::reads(ast, ch, vars) {
                found = true;
            }
        });
        found
    }

    pub fn returned(ast: &Ast, mut n: NodeId) -> Option<VarDefId> {
        let node = &ast.nodes[n];
        if let NodeKind::Return { vals, .. } = &node.kind
            && vals.len() == 1
        {
            n = vals[0];
        }
        if let NodeKind::Ident { .. } = &ast.nodes[n].kind {
            ast.nodes[n].vdef
        } else {
            None
        }
    }

    pub fn min_max_shaped(ast: &Ast, k_spec: FnSpecId) -> bool {
        let spec = &ast.fnspecs[k_spec];
        let Some(body_id) = spec.body else {
            return false;
        };
        if spec.params.len() != 2 || spec.rets.len() != 1 {
            return false;
        }
        let Some(t) = ast.vardefs[spec.params[0]].ty else {
            return false;
        };
        if !matches!(ast.types[t].kind, TypeKind::PrimInt(_)) {
            return false;
        }
        let p1_ty = ast.vardefs[spec.params[1]].ty;
        let ret_ty = Some(spec.rets[0]);
        if !Optimizer::same_type(ast, Some(t), p1_ty) || !Optimizer::same_type(ast, Some(t), ret_ty)
        {
            return false;
        }
        let (stmts, tail) = match &ast.nodes[body_id].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return false,
        };
        let last = if stmts.len() == 2 && tail.is_none() {
            stmts[1]
        } else if stmts.len() == 1 && tail.is_some() {
            tail.unwrap()
        } else {
            return false;
        };
        let ife_node = stmts[0];
        let (ife_cond, ife_then, ife_else) = match &ast.nodes[ife_node].kind {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => (*cond, *then_b, *else_b),
            _ => return false,
        };
        if ife_else.is_some() {
            return false;
        }
        let (then_stmts, then_tail) = match &ast.nodes[ife_then].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return false,
        };
        if then_stmts.len() != 1 || then_tail.is_some() {
            return false;
        }
        let ife_ret = then_stmts[0];
        if !matches!(ast.nodes[ife_ret].kind, NodeKind::Return { .. }) {
            return false;
        }
        let (cmp_op, cmp_lhs, cmp_rhs) = match &ast.nodes[ife_cond].kind {
            NodeKind::Binary { op, lhs, rhs } => (*op, *lhs, *rhs),
            _ => return false,
        };
        if cmp_op != TType::Lt {
            return false;
        }
        let x = Self::returned(ast, cmp_lhs);
        let y = Self::returned(ast, cmp_rhs);
        let p = Some(spec.params[0]);
        let q = Some(spec.params[1]);
        if !((x == p && y == q) || (x == q && y == p)) {
            return false;
        }
        let taken = Self::returned(ast, ife_ret);
        let other = Self::returned(ast, last);
        (taken == x && other == y) || (taken == y && other == x)
    }

    pub fn link(ast: &Ast, n: NodeId, k_spec: FnSpecId) -> bool {
        let node = &ast.nodes[n];
        if let NodeKind::Call { callee, args, .. } = &node.kind
            && let Some(info) = &node.call_info
            && info.spec == Some(k_spec)
            && info.builtin < 0
            && info.dispatch.is_empty()
            && info.fv_body.is_none()
            && matches!(ast.nodes[*callee].kind, NodeKind::Ident { .. })
            && args.len() == 2
        {
            return true;
        }
        false
    }

    pub fn ensure_carried(&mut self, loop_node: NodeId) {
        if self.carried_vars.contains_key(&loop_node) {
            return;
        }
        let mut written = HashSet::new();
        let mut local = HashSet::new();

        fn walk(
            ast: &Ast,
            n: NodeId,
            written: &mut HashSet<VarDefId>,
            local: &mut HashSet<VarDefId>,
        ) {
            let node = &ast.nodes[n];
            if let NodeKind::VarDecl { .. } = &node.kind {
                for &d in &node.defs {
                    local.insert(d);
                }
            } else if let NodeKind::ForLoop { .. } = &node.kind {
                if let Some(v) = node.vdef {
                    local.insert(v);
                }
                if let Some(idx) = node.idx_def {
                    local.insert(idx);
                }
            } else if let NodeKind::Assign { lhs, .. } = node.kind {
                if let Some(v) = Optimizer::root_var(ast, lhs) {
                    written.insert(v);
                }
            } else if let NodeKind::IncDec { lhs, .. } = node.kind {
                if let Some(v) = Optimizer::root_var(ast, lhs) {
                    written.insert(v);
                }
            } else if let NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } = node.kind
                && let Some(v) = Optimizer::root_var(ast, expr)
            {
                written.insert(v);
            }
            run_children(ast, n, |ch| walk(ast, ch, written, local));
        }

        walk(self.ast, loop_node, &mut written, &mut local);
        let out: HashSet<VarDefId> = written.into_iter().filter(|v| !local.contains(v)).collect();
        self.carried_vars.insert(loop_node, out);
    }

    pub fn try_reassoc(&mut self, c: NodeId) -> Option<NodeId> {
        if !self.can_inline || self.cur_spec.is_none() || self.loop_nodes.is_empty() {
            return None;
        }
        let k_spec = self.ast.nodes[c]
            .call_info
            .as_ref()
            .and_then(|info| info.spec)?;
        if !Self::link(self.ast, c, k_spec) || !Self::min_max_shaped(self.ast, k_spec) {
            return None;
        }
        let mut ops: Vec<(NodeId, i32)> = Vec::new();
        let mut calls: Vec<NodeId> = Vec::new();

        fn flatten(
            ast: &Ast,
            n: NodeId,
            depth: i32,
            k_spec: FnSpecId,
            ops: &mut Vec<(NodeId, i32)>,
            calls: &mut Vec<NodeId>,
        ) {
            if !Optimizer::link(ast, n, k_spec) {
                ops.push((n, depth));
                return;
            }
            calls.push(n);
            if let NodeKind::Call { args, .. } = &ast.nodes[n].kind {
                let args_copy = args.clone();
                for a in args_copy {
                    flatten(ast, a, depth + 1, k_spec, ops, calls);
                }
            }
        }
        flatten(self.ast, c, 0, k_spec, &mut ops, &mut calls);
        if ops.len() < 3 {
            return None;
        }
        let loop_node = *self.loop_nodes.last()?;
        self.ensure_carried(loop_node);
        let carried = self.carried_vars.get(&loop_node)?.clone();

        let mut ns = Vec::new();
        let mut cs = Vec::new();
        let mut deepest = 0;
        for (i, &(op_node, depth)) in ops.iter().enumerate() {
            if Self::reads(self.ast, op_node, &carried) {
                cs.push(i);
                deepest = deepest.max(depth);
            } else {
                ns.push(i);
            }
        }
        if cs.is_empty() || ns.is_empty() || deepest <= cs.len() as i32 {
            return None;
        }
        let c_line = self.ast.nodes[c].line;
        let c_expr_type = self.ast.nodes[c].expr_type;
        let blk = self.ast.new_node(
            NodeKind::Block {
                stmts: Vec::new(),
                tail: None,
                broken_at: 0,
            },
            c_line,
        );
        let mut refs = Vec::new();
        let param0 = self.ast.fnspecs[k_spec].params[0];
        let param0_ty = self.ast.vardefs[param0].ty;
        let cur_spec = self.cur_spec;

        for (i, &(op_node, _)) in ops.iter().enumerate() {
            if Optimizer::as_literal(self.ast, op_node).is_some() {
                refs.push(op_node);
                continue;
            }
            let op_line = self.ast.nodes[op_node].line;
            let name = format!("operand{}", i + 1);
            let mut nv = self.ast.vardefs[param0].clone();
            nv.is_param = false;
            nv.is_var = false;
            nv.captured = false;
            nv.name = name.clone();
            nv.owner_spec = cur_spec;
            let nv_id = self.ast.vardefs.len();
            self.ast.vardefs.push(nv);
            self.facts.insert(nv_id, VarFacts::default());

            let vd = self.ast.new_node(
                NodeKind::VarDecl {
                    is_var: false,
                    is_const: false,
                    is_global: false,
                    is_pub: false,
                    by_ref: false,
                    results: false,
                    names: vec![name.clone()],
                    ns: String::new(),
                    ty: param0_ty,
                    inits: vec![op_node],
                    doc: String::new(),
                },
                op_line,
            );
            self.ast.nodes[vd].defs = vec![nv_id].into();
            self.ast.nodes[vd].expr_type = Some(self.ast.void_type);
            if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[blk].kind {
                stmts.push(vd);
            }
            let id = self.ast.new_node(
                NodeKind::Ident {
                    name,
                    ns: String::new(),
                },
                op_line,
            );
            self.ast.nodes[id].vdef = Some(nv_id);
            self.ast.nodes[id].expr_type = param0_ty;
            refs.push(id);
        }

        let mut order = ns;
        order.extend(cs);
        let mut acc = refs[order[0]];
        for k in 1..order.len() {
            let cc = calls[k - 1];
            if let NodeKind::Call { args, .. } = &mut self.ast.nodes[cc].kind {
                *args = vec![acc, refs[order[k]]];
            }
            acc = cc;
        }
        if let NodeKind::Block { tail, .. } = &mut self.ast.nodes[blk].kind {
            *tail = Some(acc);
        }
        self.ast.nodes[blk].expr_type = c_expr_type;
        self.reassociated += 1;
        Some(self.opt(blk))
    }
}
