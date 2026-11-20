use std::collections::HashMap;

use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::clone::walk::{count_nodes, run_children};
use crate::optimize::state::*;
use crate::token::{IntStorage, TType};

pub const MAX_STRIP: i64 = 16;
pub const MAX_BODY: usize = 300;

pub struct LoopShaper<'a> {
    pub facts: &'a HashMap<VarDefId, VarFacts>,
}

impl<'a> LoopShaper<'a> {
    pub fn new(facts: &'a HashMap<VarDefId, VarFacts>) -> Self {
        Self { facts }
    }

    pub fn run(&mut self, ast: &mut Ast) {
        let specs_len = ast.fnspecs.len();
        for i in 0..specs_len {
            if ast.fnspecs[i].live
                && let Some(body) = ast.fnspecs[i].body
            {
                self.walk(ast, body);
            }
        }
    }

    pub fn walk(&mut self, ast: &mut Ast, n: NodeId) {
        if matches!(ast.nodes[n].kind, NodeKind::ForLoop { .. }) {
            self.shape_for(ast, n);
        } else if matches!(ast.nodes[n].kind, NodeKind::While { .. }) {
            self.shape_while(ast, n);
        }
        let mut chs = Vec::new();
        run_children(ast, n, |ch| chs.push(ch));
        for ch in chs {
            self.walk(ast, ch);
        }
    }

    pub fn private_scalar(&self, ast: &Ast, v: Option<VarDefId>) -> bool {
        let Some(v) = v else {
            return false;
        };
        let vd = &ast.vardefs[v];
        if vd.is_global || vd.captured || vd.ty.is_none() {
            return false;
        }
        self.facts.get(&v).is_none_or(|f| f.addrof == 0)
    }

    pub fn is_var_ref(ast: &Ast, n: NodeId, v: VarDefId) -> bool {
        if let NodeKind::Ident { .. } = ast.nodes[n].kind {
            ast.nodes[n].vdef == Some(v)
        } else {
            false
        }
    }

    pub fn writes(ast: &Ast, n: NodeId, v: VarDefId) -> bool {
        let node = &ast.nodes[n];
        if let NodeKind::Assign { lhs, .. } = node.kind
            && Self::is_var_ref(ast, lhs, v)
        {
            return true;
        }
        if let NodeKind::IncDec { lhs, .. } = node.kind
            && Self::is_var_ref(ast, lhs, v)
        {
            return true;
        }
        let mut found = false;
        run_children(ast, n, |ch| {
            if !found && Self::writes(ast, ch, v) {
                found = true;
            }
        });
        found
    }

    pub fn is_zero(ast: &Ast, n: NodeId) -> bool {
        if let NodeKind::IntLit { val, is_uns, .. } = ast.nodes[n].kind {
            !is_uns && val == 0
        } else {
            false
        }
    }

    pub fn shape_while(&mut self, ast: &mut Ast, w: NodeId) {
        let (cond, body) = match &ast.nodes[w].kind {
            NodeKind::While { cond, body } => (*cond, *body),
            _ => return,
        };
        let (c_op, c_left, c_right) = match &ast.nodes[cond].kind {
            NodeKind::Binary { op, lhs, rhs } => (*op, *lhs, *rhs),
            _ => return,
        };
        let var_node = if c_op == TType::Gt && Self::is_zero(ast, c_right) {
            Some(c_left)
        } else if c_op == TType::Lt && Self::is_zero(ast, c_left) {
            Some(c_right)
        } else {
            None
        };
        let Some(var) = var_node else {
            return;
        };
        let v = match &ast.nodes[var].kind {
            NodeKind::Ident { .. } => ast.nodes[var].vdef,
            _ => None,
        };
        let Some(v) = v else {
            return;
        };
        let vd = &ast.vardefs[v];
        if !vd.is_var {
            return;
        }
        let Some(v_ty) = vd.ty else {
            return;
        };
        if let TypeKind::PrimInt(storage) = ast.types[v_ty].kind {
            if storage == IntStorage::Varint {
                return;
            }
        } else {
            return;
        }
        if !self.private_scalar(ast, Some(v)) {
            return;
        }
        let (st, tail) = match &ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return,
        };
        if st.is_empty() {
            return;
        }
        let one = |ast: &Ast, n: NodeId| -> bool {
            if let NodeKind::IntLit { val, is_uns, .. } = ast.nodes[n].kind {
                !is_uns && val == 1
            } else {
                false
            }
        };
        let first = st[0];
        let is_dec = match &ast.nodes[first].kind {
            NodeKind::IncDec { op, lhs } => *op == TType::Dec && Self::is_var_ref(ast, *lhs, v),
            NodeKind::Assign { op, lhs, rhs } => {
                *op == TType::MinusEq && Self::is_var_ref(ast, *lhs, v) && one(ast, *rhs)
            }
            _ => false,
        };
        if !is_dec {
            return;
        }
        for &s in &st[1..] {
            if Self::writes(ast, s, v) {
                return;
            }
        }
        if let Some(t) = tail
            && Self::writes(ast, t, v)
        {
            return;
        }
        ast.nodes[w].countdown = true;
    }

    pub fn shape_for(&mut self, ast: &mut Ast, f: NodeId) {
        let body = match &ast.nodes[f].kind {
            NodeKind::ForLoop { body, .. } => *body,
            _ => return,
        };
        if count_nodes(ast, body) > MAX_BODY {
            return;
        }
        self.shape_strip(ast, f);
        if ast.nodes[f].strip_k == 0 {
            self.shape_sum(ast, f);
        }
    }

    pub fn zero_based_counter(ast: &Ast, f: NodeId) -> Option<VarDefId> {
        let node = &ast.nodes[f];
        if node.iter_kind == 2 || node.iter_kind == 3 {
            let ix = node.idx_def?;
            let ty = ast.vardefs[ix].ty?;
            if let TypeKind::PrimInt(storage) = ast.types[ty].kind
                && storage == IntStorage::I64
            {
                return Some(ix);
            }
            return None;
        }
        let iter = match &node.kind {
            NodeKind::ForLoop { iter, .. } => *iter,
            _ => return None,
        };
        let ct = if let NodeKind::RangeExpr { lo, .. } = ast.nodes[iter].kind {
            if !Self::is_zero(ast, lo) {
                return None;
            }
            ast.nodes[iter].expr_type
        } else {
            ast.nodes[iter].expr_type
        };
        let v = node.vdef?;
        let v_ty = ast.vardefs[v].ty?;
        let ct_ty = ct?;
        if let (TypeKind::PrimInt(s_v), TypeKind::PrimInt(s_ct)) =
            (&ast.types[v_ty].kind, &ast.types[ct_ty].kind)
            && s_v == s_ct
        {
            return Some(v);
        }
        None
    }

    pub fn shape_strip(&mut self, ast: &mut Ast, f: NodeId) {
        let ctr = Self::zero_based_counter(ast, f);
        let Some(ctr) = ctr else {
            return;
        };
        if ast.vardefs[ctr].captured {
            return;
        }
        let mut k: i64 = 0;
        let mut mods = Vec::new();

        fn find(ast: &Ast, n: NodeId, ctr: VarDefId, k: &mut i64, mods: &mut Vec<NodeId>) {
            let node = &ast.nodes[n];
            if let NodeKind::Binary { op, lhs, rhs } = node.kind
                && op == TType::Mod
                && LoopShaper::is_var_ref(ast, lhs, ctr)
                && let NodeKind::IntLit { val, is_uns, .. } = ast.nodes[rhs].kind
                && !is_uns
                && (2..=MAX_STRIP).contains(&val)
                && (*k == 0 || val == *k)
            {
                *k = val;
                mods.push(n);
            }
            run_children(ast, n, |ch| find(ast, ch, ctr, k, mods));
        }

        let body = match &ast.nodes[f].kind {
            NodeKind::ForLoop { body, .. } => *body,
            _ => return,
        };
        find(ast, body, ctr, &mut k, &mut mods);
        if k == 0 {
            return;
        }
        ast.nodes[f].strip_k = k as i32;
        ast.nodes[f].lane_mods = mods.into();
    }

    pub fn pure_term(ast: &Ast, e: NodeId, s: VarDefId, ibs: &mut Vec<FnId>) -> bool {
        let node = &ast.nodes[e];
        match &node.kind {
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } | NodeKind::BoolLit(_) => true,
            NodeKind::Ident { .. } => node.vdef.is_some_and(|v| v != s),
            NodeKind::Binary { lhs, rhs, .. } => {
                Self::pure_term(ast, *lhs, s, ibs) && Self::pure_term(ast, *rhs, s, ibs)
            }
            NodeKind::Unary { op, expr } => {
                *op != TType::BitAnd && Self::pure_term(ast, *expr, s, ibs)
            }
            NodeKind::AsCast { expr, .. } => Self::pure_term(ast, *expr, s, ibs),
            NodeKind::Index { obj, idx } => {
                Self::pure_term(ast, *obj, s, ibs) && Self::pure_term(ast, *idx, s, ibs)
            }
            NodeKind::Dot { obj, .. } => {
                if node.variant.is_some() {
                    return true;
                }
                (node.is_field()
                    || node.member == BuiltinKind::Len as i32
                    || node.member == BuiltinKind::Cap as i32)
                    && Self::pure_term(ast, *obj, s, ibs)
            }
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                Self::pure_term(ast, *cond, s, ibs)
                    && Self::pure_term(ast, *then_b, s, ibs)
                    && else_b.is_none_or(|eb| Self::pure_term(ast, eb, s, ibs))
            }
            NodeKind::InlineBlock { sf, body, .. } => {
                ibs.push(*sf);
                let ok = Self::pure_term(ast, *body, s, ibs);
                ibs.pop();
                ok
            }
            NodeKind::Return { vals, .. } => {
                let target = node.target;
                if !target.is_some_and(|t| ibs.contains(&t)) {
                    return false;
                }
                for &v in vals {
                    if !Self::pure_term(ast, v, s, ibs) {
                        return false;
                    }
                }
                true
            }
            NodeKind::VarDecl { by_ref, inits, .. } => {
                if node.defs.len() != 1 || inits.len() != 1 || *by_ref {
                    return false;
                }
                let d = node.defs[0];
                let vd = &ast.vardefs[d];
                let Some(t) = vd.ty else {
                    return false;
                };
                if vd.captured
                    || !matches!(
                        ast.types[t].kind,
                        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool
                    )
                {
                    return false;
                }
                Self::pure_term(ast, inits[0], s, ibs)
            }
            NodeKind::Block { stmts, tail, .. } => {
                for &st in stmts {
                    if !Self::pure_term(ast, st, s, ibs) {
                        return false;
                    }
                }
                tail.is_none_or(|t| Self::pure_term(ast, t, s, ibs))
            }
            _ => false,
        }
    }

    pub fn shape_sum(&mut self, ast: &mut Ast, f: NodeId) {
        let body = match &ast.nodes[f].kind {
            NodeKind::ForLoop { body, .. } => *body,
            _ => return,
        };
        let (stmts, tail) = match &ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return,
        };
        let st = if stmts.len() == 1 && tail.is_none() {
            stmts[0]
        } else if stmts.is_empty() {
            let Some(t) = tail else {
                return;
            };
            t
        } else {
            return;
        };
        let (op, lhs, rhs) = match &ast.nodes[st].kind {
            NodeKind::Assign { op, lhs, rhs } => (*op, *lhs, *rhs),
            _ => return,
        };
        if op != TType::PlusEq || ast.nodes[st].pointee {
            return;
        }
        let s = match &ast.nodes[lhs].kind {
            NodeKind::Ident { .. } => ast.nodes[lhs].vdef,
            _ => None,
        };
        let Some(s_var) = s else {
            return;
        };
        let Some(s_ty) = ast.vardefs[s_var].ty else {
            return;
        };
        if !matches!(ast.types[s_ty].kind, TypeKind::PrimFloat { .. })
            || !self.private_scalar(ast, Some(s_var))
        {
            return;
        }
        let mut ibs = Vec::new();
        if !Self::pure_term(ast, rhs, s_var, &mut ibs) {
            return;
        }
        ast.nodes[f].sum_red = true;
    }
}

impl<'a> Optimizer<'a> {
    pub fn shape_loops(&mut self) {
        LoopShaper::new(&self.facts).run(self.ast);
    }
}
