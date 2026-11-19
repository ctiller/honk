//! Evidence a discharge may not use, judged statically (targets §5.2):
//! `verified(proven)` forbids `sorry`, `fuzz`, and `runtime_check()`,
//! `verified(abortfree)` (and `total`) forbids `sorry`, and a demand (a
//! `proof` declaration's `by`) forbids `sorry` and `runtime_check()` (proofs
//! §4.1, §4.4). The walk in the parent module reports `runtime_check()` in an
//! executable function.

use crate::ast::*;
use crate::clone::children;

use super::Checks;

/// The evidence call `id` makes, if any: `::sorry` reaches the builtin from
/// the global namespace (language §11.1), and a plain `sorry` does unless
/// `shadowed` names it (a block parameter, §7.6).
fn evidence(ast: &Ast, id: NodeId, shadowed: &[String]) -> Option<&'static str> {
    let NodeKind::Call { callee, .. } = &ast.nodes[id].kind else {
        return None;
    };
    let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind else {
        return None;
    };
    if !ns.is_empty() {
        return None;
    }
    let bare = match name.strip_prefix("::") {
        Some(rest) => rest,
        None if shadowed.iter().any(|s| s == name) => return None,
        None => name,
    };
    ["sorry", "fuzz", "runtime_check"]
        .into_iter()
        .find(|e| bare == *e)
}

struct Scan<'s> {
    proven: bool,
    /// The `verified(abortfree)` or `verified(total)` property, which
    /// forbids `sorry` (proofs §4.1).
    abortfree: Option<&'static str>,
    /// Block parameters, whose calls are no evidence.
    shadowed: &'s [String],
    /// Whether `runtime_check()` is reported here, not by the walk.
    all: bool,
}

impl Scan<'_> {
    /// `demand` while in a demand's own `by` block; an `assert` nested
    /// there proves itself, not the demand.
    fn node(&self, ast: &Ast, id: NodeId, demand: bool, errors: &mut Vec<(NodeId, String)>) {
        match &ast.nodes[id].kind {
            NodeKind::FnDecl(_) => return,
            NodeKind::AssertStmt { expr, by_block } => {
                self.node(ast, *expr, false, errors);
                if let Some(b) = by_block {
                    self.by_sorry(ast, *b, errors);
                    self.node(ast, *b, false, errors);
                }
                return;
            }
            NodeKind::ProofBy { by_block, .. } => self.by_sorry(ast, *by_block, errors),
            NodeKind::CalcStmt(steps) => {
                for st in steps {
                    if let Some(b) = st.by_block {
                        self.by_sorry(ast, b, errors);
                    }
                }
            }
            _ => {}
        }
        if let Some(e) = evidence(ast, id, self.shadowed)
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

    /// A `sorry` statement of the `by` block `b`, which `verified(abortfree)`
    /// forbids (proofs §4.1): a call of `sorry` elsewhere is no evidence.
    fn by_sorry(&self, ast: &Ast, b: NodeId, errors: &mut Vec<(NodeId, String)>) {
        let Some(p) = self.abortfree else { return };
        if self.proven {
            return;
        }
        let NodeKind::Block { stmts, tail, .. } = &ast.nodes[b].kind else {
            return;
        };
        for &st in stmts.iter().chain(tail.iter()) {
            if evidence(ast, st, self.shadowed) == Some("sorry") {
                errors.push((st, format!("verified({p}) forbids sorry")));
            }
        }
    }
}

impl Checks<'_> {
    /// The evidence function `f`'s body, `by` block, and contracts use that
    /// its `verified(...)` or, for a `proof` declaration, its demand forbids.
    pub(super) fn forbidden_evidence(&mut self, ast: &Ast, f: FnId) {
        let sf = &ast.functions[f];
        let proven = sf.verified_props.iter().any(|p| p == "proven");
        let abortfree = abortfree_property(sf);
        if !proven && !sf.is_proof && abortfree.is_none() {
            return;
        }
        let shadowed: Vec<String> = sf.generics.iter().map(|g| g.name.clone()).collect();
        let ghost = Scan {
            proven,
            abortfree,
            shadowed: &shadowed,
            all: true,
        };
        for c in &sf.contracts {
            ghost.node(ast, c.expr, false, &mut self.errors);
        }
        if let Some(body) = sf.body {
            let scan = Scan {
                proven,
                abortfree,
                shadowed: &shadowed,
                all: sf.is_proof,
            };
            scan.node(ast, body, false, &mut self.errors);
        }
        if let Some(b) = sf.by_block {
            ghost.by_sorry(ast, b, &mut self.errors);
            ghost.node(ast, b, sf.is_proof, &mut self.errors);
        }
    }
}

/// The property naming `f` abortfree (proofs §4.1): `abortfree`, `total`
/// (which includes it), or, for a function nested in one, `abortfree`.
pub(crate) fn abortfree_property(f: &SFunction) -> Option<&'static str> {
    if !f.checkfree || f.is_spec || f.is_proof || f.is_property {
        return None;
    }
    if !f.verified_props.iter().any(|p| p == "abortfree")
        && f.verified_props.iter().any(|p| p == "total")
    {
        return Some("total");
    }
    Some("abortfree")
}
