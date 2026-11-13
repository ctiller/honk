//! Evidence a discharge may not use, judged statically (targets §5.2):
//! `verified(proven)` forbids `sorry`, `fuzz`, and `runtime_check()`, and a
//! demand (a `proof` declaration's `by`) forbids `sorry` and
//! `runtime_check()` (proofs §4.1, §4.4). The walk in the parent module
//! reports `runtime_check()` in an executable function.

use crate::ast::*;
use crate::clone::children;

use super::Checks;

/// The evidence call `id` makes, if any.
fn evidence(ast: &Ast, id: NodeId) -> Option<&'static str> {
    let NodeKind::Call { callee, .. } = &ast.nodes[id].kind else {
        return None;
    };
    let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind else {
        return None;
    };
    if !ns.is_empty() {
        return None;
    }
    ["sorry", "fuzz", "runtime_check"]
        .into_iter()
        .find(|e| name == e)
}

struct Scan {
    proven: bool,
    /// Whether `runtime_check()` is reported here, not by the walk.
    all: bool,
}

impl Scan {
    /// `demand` while in a demand's own `by` block; an `assert` nested
    /// there proves itself, not the demand.
    fn node(&self, ast: &Ast, id: NodeId, demand: bool, errors: &mut Vec<(NodeId, String)>) {
        match &ast.nodes[id].kind {
            NodeKind::FnDecl(_) => return,
            NodeKind::AssertStmt { expr, by_block } => {
                self.node(ast, *expr, false, errors);
                if let Some(b) = by_block {
                    self.node(ast, *b, false, errors);
                }
                return;
            }
            _ => {}
        }
        if let Some(e) = evidence(ast, id)
            && (self.all || e != "runtime_check")
        {
            if self.proven {
                errors.push((id, format!("verified(proven) forbids {e}")));
            } else if demand && e != "fuzz" {
                errors.push((id, format!("demand cannot be discharged with {e}")));
            }
        }
        children(ast, id, |c| self.node(ast, c, demand, errors));
    }
}

impl Checks<'_> {
    /// The evidence function `f`'s body, `by` block, and contracts use that
    /// its `verified(...)` or, for a `proof` declaration, its demand forbids.
    pub(super) fn forbidden_evidence(&mut self, ast: &Ast, f: FnId) {
        let sf = &ast.functions[f];
        let proven = sf.verified_props.iter().any(|p| p == "proven");
        if !proven && !sf.is_proof {
            return;
        }
        let ghost = Scan { proven, all: true };
        for c in &sf.contracts {
            ghost.node(ast, c.expr, false, &mut self.errors);
        }
        if let Some(body) = sf.body {
            let scan = Scan {
                proven,
                all: sf.is_proof,
            };
            scan.node(ast, body, false, &mut self.errors);
        }
        if let Some(b) = sf.by_block {
            ghost.node(ast, b, sf.is_proof, &mut self.errors);
        }
    }
}
