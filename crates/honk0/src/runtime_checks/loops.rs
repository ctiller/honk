//! Loop contracts discharged by `runtime_check()` check at the loop head
//! (language §6.4): on entry, at the back edge, and at each `continue`. A
//! range `for` checks with its variable at the range's start on entry and
//! one past its value on return; an array `for` with its index binder
//! likewise. A `decreases` snapshots its measure where an iteration begins.

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::diag::Line;
use crate::token::TType;

use super::{Checks, binding, block, check, ident, int, runtime_check_in};

/// One loop's checked contracts, and the binder (empty for none) that the
/// head binds to its start on entry and to one past its value on return.
struct Head {
    invs: Vec<(NodeId, Line)>,
    decs: Vec<(NodeId, Line, String)>,
    var: String,
    line: Line,
}

fn binary(ast: &mut Ast, op: TType, lhs: NodeId, rhs: NodeId, line: Line) -> NodeId {
    ast.new_node(NodeKind::Binary { op, lhs, rhs }, line)
}

fn mentions(ast: &Ast, id: NodeId, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    if let NodeKind::Ident { name: n, ns } = &ast.nodes[id].kind
        && n == name
        && ns.is_empty()
    {
        return true;
    }
    let mut found = false;
    children(ast, id, |c| found |= mentions(ast, c, name));
    found
}

fn writes(ast: &Ast, id: NodeId) -> bool {
    if matches!(
        ast.nodes[id].kind,
        NodeKind::Call { .. } | NodeKind::Assign { .. } | NodeKind::IncDec { .. }
    ) {
        return true;
    }
    let mut found = false;
    children(ast, id, |c| found |= writes(ast, c));
    found
}

impl Head {
    /// The checks where the head is reached: `init` (if any) binds the
    /// binder first; `back` adds the `decreases` comparisons of a return.
    fn site(&self, ast: &mut Ast, init: Option<NodeId>, back: bool) -> NodeId {
        let mut stmts = Vec::new();
        if let Some(init) = init
            && !self.var.is_empty()
        {
            stmts.push(binding(ast, &self.var, init, self.line));
        }
        for &(p, line) in &self.invs {
            let cond = clone_tree(ast, p);
            stmts.push(check(ast, cond, "invariant contract failed", line));
        }
        for (d, line, snap) in &self.decs {
            let (d, line) = (*d, *line);
            let measure = clone_tree(ast, d);
            let zero = int(ast, 0, line);
            let cond = binary(ast, TType::GtEq, measure, zero, line);
            stmts.push(check(ast, cond, "decreases contract failed", line));
            if back {
                let measure = clone_tree(ast, d);
                let before = ident(ast, snap, line);
                let cond = binary(ast, TType::Lt, measure, before, line);
                stmts.push(check(ast, cond, "decreases contract failed", line));
            }
        }
        block(ast, stmts, None, self.line)
    }

    fn return_site(&self, ast: &mut Ast) -> NodeId {
        if self.var.is_empty() {
            return self.site(ast, None, true);
        }
        let var = ident(ast, &self.var, self.line);
        let one = int(ast, 1, self.line);
        let next = binary(ast, TType::Plus, var, one, self.line);
        self.site(ast, Some(next), true)
    }

    /// Each `continue` returning to this loop's head checks first.
    fn continues(&self, ast: &mut Ast, id: NodeId) {
        match ast.nodes[id].kind {
            NodeKind::Continue => {
                let line = ast.nodes[id].line;
                let again = ast.new_node(NodeKind::Continue, line);
                let site = self.return_site(ast);
                ast.nodes[id].kind = NodeKind::Block {
                    stmts: vec![site],
                    tail: Some(again),
                    broken_at: -1,
                };
                return;
            }
            NodeKind::While { .. }
            | NodeKind::LoopExpr { .. }
            | NodeKind::ForLoop { .. }
            | NodeKind::FnDecl(_)
            | NodeKind::FunVal { .. } => return,
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.continues(ast, c);
        }
    }

    /// `{ snapshots; { body } return-site }`.
    fn body(&self, ast: &mut Ast, body: NodeId) -> NodeId {
        let mut stmts = Vec::new();
        for (d, line, snap) in &self.decs {
            let measure = clone_tree(ast, *d);
            stmts.push(binding(ast, snap, measure, *line));
        }
        stmts.push(body);
        stmts.push(self.return_site(ast));
        block(ast, stmts, None, self.line)
    }
}

impl Checks<'_> {
    /// The checked contracts leading a loop `body`; `elem` is an element
    /// binder they cannot name, since it is arbitrary at the head.
    fn head(&mut self, ast: &Ast, body: NodeId, ns: &str, var: &str, elem: &str) -> Head {
        let line = ast.nodes[body].line;
        let mut head = Head {
            invs: vec![],
            decs: vec![],
            var: var.to_owned(),
            line,
        };
        let NodeKind::Block { stmts, .. } = &ast.nodes[body].kind else {
            return head;
        };
        for &s in stmts {
            let NodeKind::ContractStmt(c) = &ast.nodes[s].kind else {
                break;
            };
            let NodeKind::ProofBy { expr, by_block } = ast.nodes[c.expr].kind else {
                continue;
            };
            let Some(at) = runtime_check_in(ast, Some(by_block)) else {
                continue;
            };
            if mentions(ast, expr, elem) {
                let msg = format!(
                    "runtime_check cannot check a loop contract naming `{elem}`, which is arbitrary at the loop head (§6.4)"
                );
                self.errors.push((at, msg));
            } else if self.evaluable(ast, expr, ns, at) {
                if c.kind == ContractKind::Invariant {
                    head.invs.push((expr, c.line));
                } else {
                    let snap = format!("#honk_decreases_{}", ast.nodes.len() + head.decs.len());
                    head.decs.push((expr, c.line, snap));
                }
            }
        }
        head
    }
}

/// The loop at `id` becomes `{ hoists; entry; loop }`; returns the new loop
/// node, whose body the caller replaces.
fn wrap(
    ast: &mut Ast,
    id: NodeId,
    body: NodeId,
    head: &Head,
    entry: NodeId,
    hoists: Vec<NodeId>,
) -> NodeId {
    head.continues(ast, body);
    let line = ast.nodes[id].line;
    let looped = ast.new_node(ast.nodes[id].kind.clone(), line);
    let mut stmts = hoists;
    stmts.push(entry);
    ast.nodes[id].kind = NodeKind::Block {
        stmts,
        tail: Some(looped),
        broken_at: -1,
    };
    looped
}

pub(super) fn lower(checks: &mut Checks, ast: &mut Ast, id: NodeId, ns: &str) {
    if matches!(ast.nodes[id].kind, NodeKind::FnDecl(_)) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, id, |c| kids.push(c));
    for c in kids {
        lower(checks, ast, c, ns);
    }
    let line = ast.nodes[id].line;
    match ast.nodes[id].kind.clone() {
        NodeKind::While { cond, body } => {
            let head = checks.head(ast, body, ns, "", "");
            if head.invs.is_empty() && head.decs.is_empty() {
                return;
            }
            let entry = head.site(ast, None, false);
            let looped = wrap(ast, id, body, &head, entry, vec![]);
            let body = head.body(ast, body);
            ast.nodes[looped].kind = NodeKind::While { cond, body };
        }
        NodeKind::LoopExpr { body } => {
            let head = checks.head(ast, body, ns, "", "");
            if head.invs.is_empty() && head.decs.is_empty() {
                return;
            }
            let entry = head.site(ast, None, false);
            let looped = wrap(ast, id, body, &head, entry, vec![]);
            let body = head.body(ast, body);
            ast.nodes[looped].kind = NodeKind::LoopExpr { body };
        }
        NodeKind::ForLoop {
            by_ref,
            var,
            idx_var,
            idx_at,
            var_type,
            idx_type,
            mut iter,
            body,
        } => {
            let (head, start, hoists) = if let NodeKind::RangeExpr { lo, hi } = ast.nodes[iter].kind
            {
                let head = checks.head(ast, body, ns, &var, "");
                let (mut lo, mut hoists) = (lo, vec![]);
                if (!head.invs.is_empty() || !head.decs.is_empty()) && writes(ast, lo) {
                    let name = format!("#honk_invariant_lo_{}", ast.nodes.len());
                    hoists.push(binding(ast, &name, lo, line));
                    lo = ident(ast, &name, line);
                    let at = ast.nodes[iter].line;
                    iter = ast.new_node(NodeKind::RangeExpr { lo, hi }, at);
                }
                let start = clone_tree(ast, lo);
                (head, start, hoists)
            } else {
                let head = checks.head(ast, body, ns, &idx_var, &var);
                (head, int(ast, 0, line), vec![])
            };
            if head.invs.is_empty() && head.decs.is_empty() {
                return;
            }
            let entry = head.site(ast, Some(start), false);
            let looped = wrap(ast, id, body, &head, entry, hoists);
            let body = head.body(ast, body);
            ast.nodes[looped].kind = NodeKind::ForLoop {
                by_ref,
                var,
                idx_var,
                idx_at,
                var_type,
                idx_type,
                iter,
                body,
            };
        }
        _ => {}
    }
}
