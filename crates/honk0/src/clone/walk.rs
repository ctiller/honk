use std::collections::HashSet;

use crate::ast::*;
use crate::diag::Line;

pub fn children(ast: &Ast, id: NodeId, mut f: impl FnMut(NodeId)) {
    macro_rules! ch {
        ($opt:expr) => {
            if let Some(n) = $opt {
                f(n);
            }
        };
    }
    match &ast.nodes[id].kind {
        NodeKind::IntLit { .. }
        | NodeKind::FltLit { .. }
        | NodeKind::StrLit { .. }
        | NodeKind::BoolLit(_)
        | NodeKind::NullLit
        | NodeKind::SelfRef
        | NodeKind::Ident { .. }
        | NodeKind::Continue
        | NodeKind::FnDecl(_)
        | NodeKind::StructDecl(_)
        | NodeKind::EnumDecl(_)
        | NodeKind::AliasDecl(_)
        | NodeKind::EffectDecl(_)
        | NodeKind::HandlerDecl(_)
        | NodeKind::RevealStmt { .. } => {}
        NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            cap_expr,
        } => {
            for &e in elems {
                f(e);
            }
            ch!(*fill_val);
            ch!(*fill_count);
            ch!(*cap_expr);
        }
        NodeKind::StructLit { inits, .. } => {
            for fi in inits {
                f(fi.val);
            }
        }
        NodeKind::Unary { expr, .. } | NodeKind::AsCast { expr, .. } => f(*expr),
        NodeKind::Binary { lhs, rhs, .. }
        | NodeKind::RangeExpr { lo: lhs, hi: rhs }
        | NodeKind::Assign { lhs, rhs, .. } => {
            f(*lhs);
            f(*rhs);
        }
        NodeKind::Dot { obj, .. } => f(*obj),
        NodeKind::Call {
            callee,
            args,
            trailing,
            ..
        } => {
            f(*callee);
            for &a in args {
                f(a);
            }
            ch!(*trailing);
        }
        NodeKind::Index { obj, idx } => {
            f(*obj);
            f(*idx);
        }
        NodeKind::SliceExpr { obj, lo, hi, .. } => {
            f(*obj);
            ch!(*lo);
            ch!(*hi);
        }
        NodeKind::Block { stmts, tail, .. } => {
            for &st in stmts {
                f(st);
            }
            ch!(*tail);
        }
        NodeKind::EarlyBlock(b)
        | NodeKind::LoopExpr { body: b }
        | NodeKind::Defer(b)
        | NodeKind::InlineBlock { body: b, .. }
        | NodeKind::FunVal { body: b, .. } => f(*b),
        NodeKind::IfExpr {
            cond,
            then_b,
            else_b,
        } => {
            f(*cond);
            f(*then_b);
            ch!(*else_b);
        }
        NodeKind::MatchExpr { scrutinee, arms } => {
            f(*scrutinee);
            for arm in arms {
                ch!(arm.expansion);
                if let Some(pat) = &arm.pat {
                    for pi in &pat.items {
                        f(pi.lo);
                        ch!(pi.hi);
                    }
                }
                ch!(arm.body);
            }
        }
        NodeKind::While { cond, body } => {
            f(*cond);
            f(*body);
        }
        NodeKind::ForLoop { iter, body, .. } => {
            f(*iter);
            f(*body);
        }
        NodeKind::ConstFor {
            constants,
            inits,
            arms,
            body,
            ..
        } => {
            for &c in constants {
                f(c);
            }
            ch!(*body);
            for fi in inits {
                f(fi.val);
            }
            for arm in arms {
                ch!(arm.expansion);
                if let Some(pat) = &arm.pat {
                    for pi in &pat.items {
                        f(pi.lo);
                        ch!(pi.hi);
                    }
                }
                ch!(arm.body);
            }
        }
        NodeKind::Return { vals, .. } => {
            for &v in vals {
                f(v);
            }
        }
        NodeKind::Break(val) => ch!(*val),
        NodeKind::VarDecl { inits, .. } => {
            for &i in inits {
                f(i);
            }
        }
        NodeKind::IncDec { lhs, .. } => f(*lhs),
        NodeKind::WithExpr {
            handler_args,
            inline_members,
            body,
            ..
        } => {
            for &a in handler_args {
                f(a);
            }
            for m in inline_members {
                f(m.body);
            }
            f(*body);
        }
        NodeKind::ProofBy { expr, by_block } => {
            f(*expr);
            f(*by_block);
        }
        NodeKind::AssertStmt { expr, by_block } => {
            f(*expr);
            ch!(*by_block);
        }
        NodeKind::ContractStmt(contract) => f(contract.expr),
        NodeKind::CalcStmt(steps) => {
            for s in steps {
                ch!(s.lhs);
                f(s.rhs);
                ch!(s.by_block);
            }
        }
    }
}

pub fn run_children(ast: &Ast, id: NodeId, mut f: impl FnMut(NodeId)) {
    let node = &ast.nodes[id];
    if let NodeKind::Call { callee, args, .. } = &node.kind {
        f(*callee);
        for &a in args {
            f(a);
        }
        if let Some(info) = &node.call_info {
            if let Some(b) = info.fv_body {
                f(b);
            }
            if let Some(d) = info.default_init {
                f(d);
            }
        }
        return;
    }
    children(ast, id, f);
}

pub fn count_nodes(ast: &Ast, id: NodeId) -> usize {
    let mut count = 1;
    run_children(ast, id, |ch| {
        count += count_nodes(ast, ch);
    });
    count
}

/// Whether `id` holds a call or a function value.
fn has_call(ast: &Ast, id: NodeId) -> bool {
    if matches!(
        ast.nodes[id].kind,
        NodeKind::Call { .. } | NodeKind::FunVal { .. }
    ) {
        return true;
    }
    let mut found = false;
    run_children(ast, id, |ch| found = found || has_call(ast, ch));
    found
}

pub fn returns_to(ast: &Ast, id: NodeId, sf: FnId) -> bool {
    let node = &ast.nodes[id];
    if matches!(node.kind, NodeKind::Return { .. }) && node.target == Some(sf) {
        return true;
    }
    let mut found = false;
    run_children(ast, id, |ch| {
        if !found && returns_to(ast, ch, sf) {
            found = true;
        }
    });
    found
}

pub fn may_reach_local(ast: &Ast, id: NodeId, v: VarDefId) -> bool {
    // A captured local is reached by whatever calls the nested function
    // capturing it, so by any call (§7.3: a value that does not access the
    // local, such as `return []`, coexists with it).
    if ast.vardefs[v].captured && has_call(ast, id) {
        return true;
    }
    let reaches = |r: &Roots| -> bool {
        if r.unknown {
            return true;
        }
        for a in &r.alts {
            if a.root == Some(v) || !a.exact {
                return true;
            }
        }
        false
    };
    let mut found = false;
    fn walk(
        ast: &Ast,
        m: NodeId,
        v: VarDefId,
        reaches: &impl Fn(&Roots) -> bool,
        found: &mut bool,
    ) {
        if *found {
            return;
        }
        let node = &ast.nodes[m];
        if matches!(node.kind, NodeKind::Ident { .. })
            && let Some(d) = node.vdef
        {
            if d == v {
                *found = true;
                return;
            }
            let d_def = &ast.vardefs[d];
            if !d_def.is_global
                && !d_def.is_param
                && let Some(d_ty) = d_def.ty
            {
                let refs = matches!(
                    ast.types[d_ty].kind,
                    TypeKind::Ref { .. } | TypeKind::Slice { .. }
                );
                if (refs
                    && (!d_def.ref_root_known
                        || d_def.ref_prov.roots.alts.is_empty()
                        || reaches(&d_def.ref_prov.roots)))
                    || reaches(&d_def.contents)
                {
                    *found = true;
                    return;
                }
            }
        }
        run_children(ast, m, |ch| walk(ast, ch, v, reaches, found));
    }
    walk(ast, id, v, &reaches, &mut found);
    found
}

#[derive(Debug, Clone, Default)]
pub struct NamedResultStop {
    pub local: Option<VarDefId>,
    pub why: String,
    pub at: Option<NodeId>,
}

/// The single-name locals a function body declares in its own frame: in its
/// blocks and the blocks of its `if` and `match` arms and loop bodies, at
/// any depth (language §7.3: a named result is any local the returns name),
/// but not in nested functions or blocks passed to calls. A named result
/// declared in a loop body is rebuilt at the destination on each pass
/// (codegen: `decl_stack_local`).
pub fn frame_locals(ast: &Ast, fn_body: NodeId) -> HashSet<VarDefId> {
    fn walk(ast: &Ast, n: NodeId, out: &mut HashSet<VarDefId>) {
        match &ast.nodes[n].kind {
            NodeKind::Block { stmts, tail, .. } => {
                for &st in stmts {
                    let st_node = &ast.nodes[st];
                    if matches!(st_node.kind, NodeKind::VarDecl { .. }) && st_node.defs.len() == 1 {
                        out.insert(st_node.defs[0]);
                    }
                    walk(ast, st, out);
                }
                if let Some(t) = tail {
                    walk(ast, *t, out);
                }
            }
            NodeKind::EarlyBlock(b) => walk(ast, *b, out),
            NodeKind::IfExpr { then_b, else_b, .. } => {
                walk(ast, *then_b, out);
                if let Some(e) = else_b {
                    walk(ast, *e, out);
                }
            }
            NodeKind::MatchExpr { arms, .. } => {
                for b in arms.iter().filter_map(|a| a.body) {
                    walk(ast, b, out);
                }
            }
            NodeKind::While { body, .. }
            | NodeKind::LoopExpr { body }
            | NodeKind::ForLoop { body, .. } => walk(ast, *body, out),
            _ => {}
        }
    }
    let mut out = HashSet::new();
    walk(ast, fn_body, &mut out);
    out
}

pub fn named_result_of(
    ast: &Ast,
    fn_body: NodeId,
    target: FnId,
    nrets: usize,
    result_idx: usize,
    stop_out: Option<&mut NamedResultStop>,
) -> Option<VarDefId> {
    let NodeKind::Block { tail, .. } = &ast.nodes[fn_body].kind else {
        return None;
    };
    let top_locals = frame_locals(ast, fn_body);
    struct ReturnCollector<'a> {
        ast: &'a Ast,
        target: FnId,
        nrets: usize,
        result_idx: usize,
        top_locals: &'a HashSet<VarDefId>,
        cand: Option<VarDefId>,
        others: Vec<NodeId>,
        stop: String,
        stop_at: Option<NodeId>,
    }

    impl ReturnCollector<'_> {
        fn walk(&mut self, n: NodeId) {
            let node = &self.ast.nodes[n];
            if let NodeKind::Return { vals, .. } = &node.kind
                && node.target == Some(self.target)
            {
                if vals.len() != self.nrets {
                    if self.stop.is_empty() {
                        self.stop = "a return forwards several results of a call".into();
                        self.stop_at = Some(n);
                    }
                } else if self.result_idx < vals.len() {
                    let val = vals[self.result_idx];
                    let vdef = if matches!(self.ast.nodes[val].kind, NodeKind::Ident { .. }) {
                        self.ast.nodes[val].vdef
                    } else {
                        None
                    };
                    if let Some(v) = vdef.filter(|v| self.top_locals.contains(v)) {
                        if let Some(c) = self.cand
                            && c != v
                            && self.stop.is_empty()
                        {
                            self.stop =
                                format!("another return hands back `{}`", self.ast.vardefs[v].name);
                            self.stop_at = Some(val);
                        }
                        if self.cand.is_none() {
                            self.cand = Some(v);
                        }
                    } else {
                        self.others.push(val);
                    }
                }
            }
            run_children(self.ast, n, |ch| self.walk(ch));
        }
    }

    let mut collector = ReturnCollector {
        ast,
        target,
        nrets,
        result_idx,
        top_locals: &top_locals,
        cand: None,
        others: Vec::new(),
        stop: String::new(),
        stop_at: None,
    };
    collector.walk(fn_body);
    let ReturnCollector {
        mut cand,
        mut others,
        mut stop,
        mut stop_at,
        ..
    } = collector;

    if let Some(tail_id) = *tail
        && nrets == 1
    {
        let tail_node = &ast.nodes[tail_id];
        if let Some(et) = tail_node.expr_type
            && !matches!(ast.types[et].kind, TypeKind::Void)
        {
            let vdef = if matches!(tail_node.kind, NodeKind::Ident { .. }) {
                tail_node.vdef
            } else {
                None
            };
            if let Some(v) = vdef.filter(|v| top_locals.contains(v)) {
                if let Some(c) = cand
                    && c != v
                    && stop.is_empty()
                {
                    stop = format!("another return hands back `{}`", ast.vardefs[v].name);
                    stop_at = Some(tail_id);
                }
                if cand.is_none() {
                    cand = Some(v);
                }
            } else {
                others.push(tail_id);
            }
        }
    }

    let cand_id = cand?;
    for &v in &others {
        if may_reach_local(ast, v, cand_id) && stop.is_empty() {
            stop = "another return's value may read or write it".into();
            stop_at = Some(v);
        }
    }
    if stop.is_empty() {
        return Some(cand_id);
    }
    if let Some(ns) = stop_out {
        *ns = NamedResultStop {
            local: Some(cand_id),
            why: stop,
            at: stop_at,
        };
    }
    None
}

pub fn node_vars(ast: &Ast, id: NodeId, mut f: impl FnMut(VarDefId)) {
    let node = &ast.nodes[id];
    if matches!(node.kind, NodeKind::Ident { .. })
        && let Some(v) = node.vdef
    {
        f(v);
    }
    if matches!(node.kind, NodeKind::VarDecl { .. }) {
        for &d in &node.defs {
            f(d);
        }
    }
    if matches!(node.kind, NodeKind::ForLoop { .. }) {
        if let Some(v) = node.vdef {
            f(v);
        }
        if let Some(v) = node.idx_def {
            f(v);
        }
    }
    if let NodeKind::MatchExpr { arms, .. } = &node.kind {
        for arm in arms {
            if let Some(v) = arm.binder {
                f(v);
            }
        }
    }
    if let Some(info) = &node.call_info {
        for &p in &info.fv_params {
            f(p);
        }
    }
}

pub fn named_arrays_in(
    ast: &Ast,
    tid: Option<TypeId>,
    seen: &mut HashSet<TypeId>,
    f: &mut impl FnMut(VarDefId, bool),
) {
    let Some(t) = tid else { return };
    if !seen.insert(t) {
        return;
    }
    let ty = &ast.types[t];
    match &ty.kind {
        TypeKind::PrimInt(_) => {
            if let Some(ix) = &ty.ix
                && let Some(arr) = ix.arr
            {
                f(arr, true);
            }
        }
        TypeKind::Ref { sub, pool, .. } => {
            if let Some(pool) = pool {
                f(*pool, false);
            }
            named_arrays_in(ast, Some(*sub), seen, f);
        }
        TypeKind::Slice { sub } | TypeKind::Array { sub, .. } => {
            named_arrays_in(ast, Some(*sub), seen, f);
        }
        TypeKind::Struct {
            inst: Some(inst_id),
            ..
        } => {
            for &ft in &ast.structinsts[*inst_id].ftypes {
                if let Some(ft) = ft {
                    named_arrays_in(ast, Some(ft), seen, f);
                }
            }
        }
        TypeKind::Enum {
            inst: Some(inst_id),
            ..
        } => {
            for fields in &ast.enuminsts[*inst_id].vftypes {
                for &ft in fields {
                    if let Some(ft) = ft {
                        named_arrays_in(ast, Some(ft), seen, f);
                    }
                }
            }
        }
        TypeKind::Variant { adt, .. } => {
            named_arrays_in(ast, Some(*adt), seen, f);
        }
        _ => {}
    }
}

pub fn node_named_arrays(
    ast: &Ast,
    id: NodeId,
    seen: &mut HashSet<TypeId>,
    mut f: impl FnMut(VarDefId, bool),
) {
    let node = &ast.nodes[id];
    named_arrays_in(ast, node.expr_type, seen, &mut f);
    node_vars(ast, id, |v| {
        named_arrays_in(ast, ast.vardefs[v].ty, seen, &mut f);
    });
    if let Some(info) = &node.call_info {
        for &t in &info.ret_types {
            named_arrays_in(ast, Some(t), seen, &mut f);
        }
    }
    if let NodeKind::AsCast { ty, .. } = &node.kind {
        named_arrays_in(ast, Some(node.to_type.unwrap_or(*ty)), seen, &mut f);
    }
}

fn leftmost_col(ast: &Ast, n_line: Line, start: &mut Line, c_id: NodeId) {
    let c = &ast.nodes[c_id];
    if c.line.file_idx != n_line.file_idx || c.line.line != n_line.line {
        return;
    }
    if c.line.col > 0 && (start.col == 0 || c.line.col < start.col) {
        start.col = c.line.col;
    }
    leftmost_children(ast, c_id, |child| leftmost_col(ast, n_line, start, child));
}

// A constructor's filled-in defaults are cloned from the field declaration and say
// nothing about where the constructor itself starts.
fn leftmost_children(ast: &Ast, id: NodeId, mut f: impl FnMut(NodeId)) {
    if let NodeKind::StructLit { inits, .. } = &ast.nodes[id].kind {
        for fi in inits.iter().filter(|fi| !fi.from_default) {
            f(fi.val);
        }
    } else {
        children(ast, id, f);
    }
}

pub fn loc_of_node(ast: &Ast, id: NodeId) -> (Line, Line) {
    let n = &ast.nodes[id];
    let mut start = n.line;
    leftmost_children(ast, id, |child| {
        leftmost_col(ast, n.line, &mut start, child);
    });
    let end = if n.end.line > 0 && n.end.file_idx == n.line.file_idx {
        n.end
    } else {
        start
    };
    (start, end)
}
