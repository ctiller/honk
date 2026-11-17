use std::collections::HashMap;

use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::token::{IntStorage, TType};

pub mod basecase;
pub mod fold;
pub mod inline_bind;
pub mod inliner;
pub mod loops;
pub mod reassoc;
pub mod state;
pub mod tre;
pub mod tre_analysis;

pub use state::*;

impl<'a> Optimizer<'a> {
    pub fn run(ast: &mut Ast, level: i32) -> Optimizer<'_> {
        let (nc, ncu) = if level == 1 { (8, 48) } else { (16, 96) };
        let mut opt = Optimizer {
            ast,
            nc,
            ncu,
            can_inline: false,
            cur_spec: None,
            inlined: 0,
            folded: 0,
            propagated: 0,
            tail_loops: 0,
            base_cases: 0,
            reassociated: 0,
            facts: HashMap::new(),
            consts: HashMap::new(),
            postorder: Vec::new(),
            inline_info: HashMap::new(),
            depth: 0,
            loop_depth: 0,
            cold_depth: 0,
            branch_depth: 0,
            defer_once: false,
            deferred: Vec::new(),
            base_case: BaseCaseState::default(),
            carried_vars: HashMap::new(),
            loop_nodes: Vec::new(),
            viewed: None,
        };

        opt.reach_roots();
        for &sp in &opt.postorder.clone() {
            if let Some(body) = opt.ast.fnspecs[sp].body {
                opt.analyze(body);
            }
        }
        for g in opt.ast.globals.clone() {
            opt.analyze(g);
        }

        opt.can_inline = false;
        for g in opt.ast.globals.clone() {
            opt.opt_global(g);
        }

        opt.can_inline = true;
        for sp in opt.postorder.clone() {
            opt.cur_spec = Some(sp);
            opt.setup_base_case(sp);
            opt.tail_recurse(sp);
            // Keep frame exits and their calls intact until trampoline lowering.
            opt.can_inline = !opt.ast.fnspecs[sp].body.is_some_and(|b| opt.has_become(b));
            opt.opt_body(sp);
            opt.can_inline = true;
            opt.scan(sp);
        }
        opt.cur_spec = None;

        for g in opt.ast.globals.clone() {
            opt.opt_global(g);
        }

        for sp in opt.ast.fnspecs.iter_mut() {
            sp.live = false;
            sp.uses = 0;
        }
        opt.postorder.clear();
        opt.reach_roots();
        opt.shape_loops();
        opt
    }

    pub fn jumps(ast: &Ast, st: NodeId) -> bool {
        match &ast.nodes[st].kind {
            NodeKind::Return { .. } | NodeKind::Break(_) | NodeKind::Continue => true,
            NodeKind::Call { .. } => ast.nodes[st].call_info.as_ref().is_some_and(|ci| {
                ci.builtin == BuiltinKind::Abort as i32
                    || ci.builtin == BuiltinKind::Exit as i32
                    || ci.builtin == BuiltinKind::NativeStackOverflowAbort as i32
            }),
            _ => false,
        }
    }

    pub fn leaves(ast: &Ast, b: NodeId) -> bool {
        let NodeKind::Block { stmts, tail, .. } = &ast.nodes[b].kind else {
            return false;
        };
        if tail.is_some() || stmts.is_empty() {
            return false;
        }
        let last = *stmts.last().unwrap();
        Self::jumps(ast, last) && !matches!(ast.nodes[last].kind, NodeKind::Continue)
    }

    pub fn scalar_type(ast: &Ast, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| match &ast.types[t].kind {
            TypeKind::PrimBool | TypeKind::PrimFloat { .. } => true,
            TypeKind::PrimInt(s) => *s != IntStorage::Varint,
            _ => false,
        })
    }

    pub fn unwritten(ast: &Ast, facts: &HashMap<VarDefId, VarFacts>, d: VarDefId) -> bool {
        if !Self::scalar_type(ast, ast.vardefs[d].ty) {
            return false;
        }
        facts.get(&d).is_none_or(|f| f.writes == 0 && f.addrof == 0)
    }

    pub fn as_literal(ast: &Ast, n: NodeId) -> Option<NodeId> {
        match &ast.nodes[n].kind {
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } | NodeKind::BoolLit(_) => Some(n),
            _ => None,
        }
    }

    pub fn same_type(ast: &Ast, a: Option<TypeId>, b: Option<TypeId>) -> bool {
        if a == b {
            return true;
        }
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        let (ta, tb) = (&ast.types[a], &ast.types[b]);
        match (&ta.kind, &tb.kind) {
            (TypeKind::PrimInt(sa), TypeKind::PrimInt(sb)) => sa == sb,
            (TypeKind::PrimFloat { is_f32: fa }, TypeKind::PrimFloat { is_f32: fb }) => fa == fb,
            (TypeKind::PrimBool, TypeKind::PrimBool) | (TypeKind::Void, TypeKind::Void) => true,
            _ => false,
        }
    }

    pub fn int_type_of(ast: &Ast, n: NodeId) -> Option<TypeId> {
        let t = ast.nodes[n].expr_type?;
        match ast.types[t].kind {
            TypeKind::PrimInt(s) if s != IntStorage::Varint => Some(t),
            _ => None,
        }
    }

    pub fn new_int(&mut self, at: NodeId, v: i64) -> NodeId {
        let t = self.ast.nodes[at].expr_type;
        let is_uns = v < 0
            && t.is_some_and(|tid| {
                matches!(self.ast.types[tid].kind, TypeKind::PrimInt(IntStorage::U64))
            });
        let line = self.ast.nodes[at].line;
        let r = self.ast.new_node(
            NodeKind::IntLit {
                val: v,
                attr: String::new(),
                is_uns,
            },
            line,
        );
        self.ast.nodes[r].expr_type = t;
        self.folded += 1;
        r
    }

    pub fn new_flt(&mut self, at: NodeId, v: f64) -> NodeId {
        let t = self.ast.nodes[at].expr_type;
        let line = self.ast.nodes[at].line;
        let r = self.ast.new_node(
            NodeKind::FltLit {
                val: v,
                attr: String::new(),
            },
            line,
        );
        self.ast.nodes[r].expr_type = t;
        self.folded += 1;
        r
    }

    pub fn new_bool(&mut self, at: NodeId, v: bool) -> NodeId {
        let t = self.ast.nodes[at].expr_type;
        let line = self.ast.nodes[at].line;
        let r = self.ast.new_node(NodeKind::BoolLit(v), line);
        self.ast.nodes[r].expr_type = t;
        self.folded += 1;
        r
    }

    pub fn empty_block(&mut self, at: NodeId) -> NodeId {
        let line = self.ast.nodes[at].line;
        let b = self.ast.new_node(
            NodeKind::Block {
                stmts: Vec::new(),
                tail: None,
                broken_at: -1,
            },
            line,
        );
        self.ast.nodes[b].expr_type = Some(self.ast.void_type);
        b
    }

    pub fn clone_lit(&mut self, lit: NodeId, use_type: Option<TypeId>) -> NodeId {
        let it = match use_type.map(|t| &self.ast.types[t].kind) {
            Some(TypeKind::PrimInt(s)) => *s,
            _ => IntStorage::I64,
        };
        let line = self.ast.nodes[lit].line;
        let lit_type = self.ast.nodes[lit].expr_type;
        let kind = match &self.ast.nodes[lit].kind {
            NodeKind::IntLit { val, attr, is_uns } => {
                if it != IntStorage::Varint && !*is_uns {
                    let v = wrap_storage(*val, it);
                    let attr = if v == *val {
                        attr.clone()
                    } else {
                        String::new()
                    };
                    NodeKind::IntLit {
                        val: v,
                        attr,
                        is_uns: it == IntStorage::U64 && v < 0,
                    }
                } else {
                    NodeKind::IntLit {
                        val: *val,
                        attr: attr.clone(),
                        is_uns: *is_uns,
                    }
                }
            }
            NodeKind::FltLit { val, attr } => {
                let is_f32_val = lit_type.is_some_and(|t| is_f32(&self.ast.types[t]));
                let v = if is_f32_val {
                    flt_at_f32(*val, attr)
                } else {
                    *val
                };
                // The text gives a literal's value at its own type: an f64
                // one used at f32 (an adaptable `let`'s, §6.3) rounds that
                // f64 value.
                let use_f32 = use_type.map_or(is_f32_val, |t| is_f32(&self.ast.types[t]));
                NodeKind::FltLit {
                    val: v,
                    attr: if use_f32 == is_f32_val {
                        attr.clone()
                    } else {
                        String::new()
                    },
                }
            }
            NodeKind::BoolLit(b) => NodeKind::BoolLit(*b),
            _ => unreachable!(),
        };
        let r = self.ast.new_node(kind, line);
        self.ast.nodes[r].expr_type = use_type.or(lit_type);
        r
    }

    pub fn reach(&mut self, sp: FnSpecId) {
        if self.ast.fnspecs[sp].live {
            return;
        }
        self.ast.fnspecs[sp].live = true;
        let Some(body) = self.ast.fnspecs[sp].body else {
            return;
        };
        self.reach_tree(body);
        self.postorder.push(sp);
    }

    pub fn reach_roots(&mut self) {
        if let Some(mainsf) = self.ast.main_function()
            && let Some(&sp) = self.ast.functions[mainsf].specs.first()
        {
            self.reach(sp);
        }
        let roots: Vec<FnSpecId> = self
            .ast
            .functions
            .iter()
            .filter(|&sf| (sf.is_thread || sf.is_export) && !sf.specs.is_empty())
            .map(|sf| sf.specs[0])
            .collect();
        for sp in roots {
            self.reach(sp);
        }
        for g in self.ast.globals.clone() {
            self.reach_tree(g);
        }
    }

    pub fn reach_tree(&mut self, n: NodeId) {
        if let Some(ci) = &self.ast.nodes[n].call_info {
            let spec = ci.spec;
            let builtin = ci.builtin;
            let fmt_specs: Vec<FnSpecId> = ci.fmt_specs.iter().map(|(_, sp)| *sp).collect();
            let dispatch = ci.dispatch.clone();
            if let Some(sp) = spec {
                if builtin < 0 {
                    self.ast.fnspecs[sp].uses += 1;
                }
                self.reach(sp);
            }
            for fs in fmt_specs {
                self.ast.fnspecs[fs].uses += 1;
                self.reach(fs);
            }
            for d in dispatch {
                self.ast.fnspecs[d].uses += 1;
                self.reach(d);
            }
        }
        let mut chs = Vec::new();
        crate::clone::run_children(self.ast, n, |ch| chs.push(ch));
        for ch in chs {
            self.reach_tree(ch);
        }
    }

    pub fn analyze(&mut self, n: NodeId) {
        match &self.ast.nodes[n].kind {
            NodeKind::Assign { lhs, .. } | NodeKind::IncDec { lhs, .. } => {
                if let Some(vdef) = self.ast.nodes[*lhs].vdef {
                    self.facts.entry(vdef).or_default().writes += 1;
                }
            }
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => {
                if let Some(vdef) = self.ast.nodes[*expr].vdef {
                    self.facts.entry(vdef).or_default().addrof += 1;
                }
            }
            NodeKind::Call { .. } => {
                let an = self.ast.arg_nodes(n);
                for (k, &arg) in an.iter().enumerate() {
                    if let Some(vdef) = self.ast.nodes[arg].vdef
                        && Self::hooked_by_ref(self.ast, n, k)
                    {
                        self.facts.entry(vdef).or_default().addrof += 1;
                    }
                }
            }
            _ => {}
        }
        let mut chs = Vec::new();
        crate::clone::run_children(self.ast, n, |ch| chs.push(ch));
        for ch in chs {
            self.analyze(ch);
        }
    }

    pub fn around(ast: &Ast, n: NodeId, ch: NodeId) -> i32 {
        match &ast.nodes[n].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                if ch == *then_b {
                    if ast.nodes[n].flat { -1 } else { 0 }
                } else {
                    (Some(ch) == *else_b && !matches!(ast.nodes[ch].kind, NodeKind::Block { .. }))
                        as i32
                }
            }
            NodeKind::MatchExpr { scrutinee, .. } => (ch != *scrutinee) as i32 * 2,
            NodeKind::Binary { op, rhs, .. } => {
                (ch == *rhs && (*op == TType::AndAnd || *op == TType::OrOr)) as i32
            }
            NodeKind::While { cond, .. } => (ch == *cond) as i32,
            NodeKind::Call { callee, .. } => {
                let fvb = ast.nodes[n].call_info.as_ref().and_then(|ci| ci.fv_body);
                (fvb.is_some() && ch != *callee && Some(ch) != fvb) as i32
            }
            NodeKind::ArrayLit { fill_val, .. } => (Some(ch) == *fill_val) as i32,
            _ => 0,
        }
    }

    pub fn opt(&mut self, n: NodeId) -> NodeId {
        let r = self.opt_node(n);
        self.ast.nodes[r].no_value |= self.ast.nodes[n].no_value;
        // What replaces a temporary a const reference names is one too.
        if r != n && self.ast.surface.temp_refs.contains(&n) {
            self.ast.surface.temp_refs.insert(r);
        }
        r
    }

    pub fn opt_in(&mut self, n: NodeId, mut ch: NodeId) -> NodeId {
        let k = Self::around(self.ast, n, ch);
        self.depth += k;
        ch = self.opt(ch);
        self.depth -= k;
        ch
    }

    pub fn viewed(&self, n: NodeId) -> bool {
        self.viewed == Some(n)
            || self.ast.nodes[n]
                .expr_type
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Slice { .. }))
    }

    pub fn opt_viewed(&mut self, n: NodeId, any_type: bool) -> NodeId {
        let outer = self.viewed;
        self.viewed = Some(n);
        let r = self.opt(n);
        self.viewed = outer;
        let is_path_or_storage = if any_type {
            Self::is_path(self.ast, r)
        } else {
            Self::names_storage(self.ast, r)
        };
        if r == n || !is_path_or_storage {
            return r;
        }
        let line = self.ast.nodes[r].line;
        let expr_type = self.ast.nodes[r].expr_type;
        let b = self.ast.new_node(
            NodeKind::Block {
                stmts: Vec::new(),
                tail: Some(r),
                broken_at: -1,
            },
            line,
        );
        self.ast.nodes[b].expr_type = expr_type;
        b
    }

    pub fn opt_rendered(&mut self, n: NodeId) -> NodeId {
        self.opt_viewed(n, true)
    }

    pub fn hooked(ast: &Ast, c: NodeId, k: usize) -> bool {
        let Some(ci) = &ast.nodes[c].call_info else {
            return false;
        };
        let first = (ci.builtin == BuiltinKind::Format as i32) as usize;
        if k >= first && k - first < ci.fmt_contexts.len() {
            let fc = ci.fmt_contexts[k - first];
            ast.nodes[fc]
                .call_info
                .as_ref()
                .is_some_and(|fci| !fci.fmt_specs.is_empty())
        } else {
            false
        }
    }

    pub fn hooked_by_ref(ast: &Ast, c: NodeId, k: usize) -> bool {
        if !Self::hooked(ast, c, k) {
            return false;
        }
        let Some(ci) = &ast.nodes[c].call_info else {
            return false;
        };
        let first = (ci.builtin == BuiltinKind::Format as i32) as usize;
        let fc = ci.fmt_contexts[k - first];
        if let Some(fc_ci) = &ast.nodes[fc].call_info {
            for &(_, sp) in &fc_ci.fmt_specs {
                let spec = &ast.fnspecs[sp];
                if spec.arg_types.len() > 1
                    && matches!(ast.types[spec.arg_types[1]].kind, TypeKind::Ref { .. })
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn is_path(ast: &Ast, mut n: NodeId) -> bool {
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = ast.nodes[n].kind
            && ast.nodes[expr]
                .expr_type
                .is_some_and(|t| !matches!(ast.types[t].kind, TypeKind::Ref { .. }))
        {
            n = expr;
        }
        match &ast.nodes[n].kind {
            NodeKind::Ident { .. } | NodeKind::Index { .. } => true,
            NodeKind::Dot { .. } => ast.nodes[n].is_field(),
            _ => false,
        }
    }

    pub fn names_storage(ast: &Ast, n: NodeId) -> bool {
        if !Self::is_path(ast, n) {
            return false;
        }
        let Some(t) = ast.nodes[n].expr_type else {
            return false;
        };
        matches!(
            ast.types[t].kind,
            TypeKind::Array { .. }
                | TypeKind::Struct { .. }
                | TypeKind::Enum { .. }
                | TypeKind::Variant { .. }
        )
    }

    pub fn code_free(ast: &Ast, n: NodeId) -> bool {
        if Self::as_literal(ast, n).is_some() || matches!(ast.nodes[n].kind, NodeKind::Ident { .. })
        {
            return true;
        }
        match &ast.nodes[n].kind {
            NodeKind::Unary { expr, .. } | NodeKind::AsCast { expr, .. } => {
                Self::code_free(ast, *expr)
            }
            NodeKind::Binary { lhs, rhs, .. } => {
                Self::code_free(ast, *lhs) && Self::code_free(ast, *rhs)
            }
            NodeKind::Dot { obj, .. } => Self::code_free(ast, *obj),
            NodeKind::Index { obj, idx } => {
                Self::code_free(ast, *obj) && Self::code_free(ast, *idx)
            }
            _ => false,
        }
    }

    pub fn opt_block(&mut self, b: NodeId) {
        self.depth += 1;
        let (stmts, tail) = match &self.ast.nodes[b].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => unreachable!(),
        };
        let mut out = Vec::with_capacity(stmts.len());
        let mut dead = false;
        for st in stmts {
            if dead {
                break;
            }
            if let Some(r) = self.opt_stmt(st) {
                dead = Self::jumps(self.ast, r);
                out.push(r);
            }
        }
        let new_tail = if let Some(t) = tail {
            if dead {
                self.ast.nodes[b].expr_type = Some(self.ast.void_type);
                None
            } else {
                Some(self.opt(t))
            }
        } else {
            None
        };
        if let NodeKind::Block {
            stmts: b_stmts,
            tail: b_tail,
            ..
        } = &mut self.ast.nodes[b].kind
        {
            *b_stmts = out;
            *b_tail = new_tail;
        }
        self.depth -= 1;
    }

    pub fn opt_stmt(&mut self, n: NodeId) -> Option<NodeId> {
        if let NodeKind::VarDecl { inits, .. } = &self.ast.nodes[n].kind {
            let new_inits: Vec<_> = inits.clone().into_iter().map(|i| self.opt(i)).collect();
            if let NodeKind::VarDecl { inits, .. } = &mut self.ast.nodes[n].kind {
                *inits = new_inits;
            }
        }
        if let NodeKind::VarDecl { names, inits, .. } = &self.ast.nodes[n].kind {
            if names.len() == 1 && inits.len() == 1 && self.ast.nodes[n].defs.len() == 1 {
                let d = self.ast.nodes[n].defs[0];
                if let Some(lit) = Self::as_literal(self.ast, inits[0])
                    && Self::unwritten(self.ast, &self.facts, d)
                {
                    self.consts.insert(d, lit);
                    if !self.ast.vardefs[d].captured {
                        return None;
                    }
                }
            }
            return Some(n);
        }
        let r = self.opt(n);
        if let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[r].kind
            && stmts.is_empty()
            && tail.is_none()
        {
            return None;
        }
        Some(r)
    }

    pub fn scan(&mut self, sp: FnSpecId) {
        let sf = self.ast.fnspecs[sp].sf;
        let mut noin = self.ast.functions[sf].is_rec
            || self.ast.fnspecs[sp].in_cycle
            || self.ast.functions[sf].is_thread
            || self.ast.functions[sf].is_export
            || self.ast.fnspecs[sp].rel_named_result;
        let multiret = self.ast.fnspecs[sp].rets.len() > 1;
        let (mut node_count, mut nest, mut nested_calls) = (0, 0, false);

        if let Some(body) = self.ast.fnspecs[sp].body {
            noin |= self.has_become(body);
            let mut stack = vec![(body, 0)];
            while let Some((n, mut d)) = stack.pop() {
                node_count += 1;
                if matches!(self.ast.nodes[n].kind, NodeKind::Block { .. }) {
                    d += 1;
                    nest = nest.max(d);
                }
                if let Some(ci) = &self.ast.nodes[n].call_info {
                    let mut check = |k: FnSpecId| {
                        let k_spec = &self.ast.fnspecs[k];
                        if !k_spec.fn_vals.is_empty() || k_spec.needs.contains(&sp) {
                            noin = true;
                        }
                        if k_spec.lex_parent.is_some() {
                            nested_calls = true;
                        }
                    };
                    if ci.builtin < 0
                        && let Some(k) = ci.spec
                    {
                        check(k);
                    }
                    for &k in &ci.dispatch {
                        check(k);
                    }
                }
                crate::clone::run_children(self.ast, n, |ch| {
                    stack.push((ch, d + Self::around(self.ast, n, ch)));
                });
            }
        }

        let info = self.inline_info.entry(sp).or_default();
        *info = InlineInfo {
            node_count,
            nest,
            nested_calls,
            no_inline: noin || multiret,
            c_inlinable: multiret && !noin,
        };
    }

    pub fn opt_body(&mut self, sp: FnSpecId) {
        let uses = self.ast.fnspecs[sp].uses;
        let Some(body) = self.ast.fnspecs[sp].body else {
            return;
        };
        self.defer_once = uses > 1;
        self.deferred.clear();
        self.opt_block(body);
        self.defer_once = false;
        if self.deferred.is_empty() {
            return;
        }
        self.scan(sp);
        let info = self.inline_info[&sp];
        let maxsize = (self.nc - 1).max((self.ncu * Self::LOOP_NCU - 1) / uses.max(1));
        let inlinable = !info.no_inline && info.node_count <= maxsize;
        let mut size = info.node_count;
        let mut any = false;
        for k in std::mem::take(&mut self.deferred) {
            let ksize = self.inline_info.get(&k).map_or(0, |i| i.node_count);
            if !inlinable || size + ksize <= maxsize {
                size += ksize;
                any = true;
            } else {
                self.ast.fnspecs[k].uses = uses;
            }
        }
        if any {
            self.opt_block(body);
        }
    }

    pub fn opt_global(&mut self, g: NodeId) {
        self.depth = 1;
        if let NodeKind::VarDecl { inits, .. } = &self.ast.nodes[g].kind {
            let new_inits: Vec<_> = inits.clone().into_iter().map(|i| self.opt(i)).collect();
            if let NodeKind::VarDecl { inits, .. } = &mut self.ast.nodes[g].kind {
                *inits = new_inits;
            }
        }
        self.depth = 0;
        let (names_len, def0, init0) = match &self.ast.nodes[g].kind {
            NodeKind::VarDecl { names, inits, .. } => (
                names.len(),
                self.ast.nodes[g].defs.first().copied(),
                inits.first().copied(),
            ),
            _ => (0, None, None),
        };
        if names_len == 1
            && let (Some(d), Some(i0)) = (def0, init0)
            && let Some(lit) = Self::as_literal(self.ast, i0)
            && Self::unwritten(self.ast, &self.facts, d)
        {
            self.consts.insert(d, lit);
        }
    }
}
