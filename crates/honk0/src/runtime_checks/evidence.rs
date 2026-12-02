//! Evidence a discharge may not use, judged statically (targets §5.2):
//! `verified(proven)` forbids `sorry`, `fuzz`, and `runtime_check()`,
//! `verified(abortfree)` (and `total`) forbids `sorry`, and a demand (a
//! `proof` declaration's `by`) forbids `sorry` and `runtime_check()` (proofs
//! §4.1, §4.4). The walk in the parent module reports `runtime_check()` in an
//! executable function.

use crate::ast::*;
use crate::clone::children;
use crate::diag::Line;

use super::Checks;

/// The evidence call `id` makes, if any: `::sorry` reaches the builtin from
/// the global namespace (language §11.1), and a plain `sorry` does unless
/// `shadowed` names it (a block parameter, §7.6).
fn evidence(ast: &Ast, id: NodeId, shadowed: &[String]) -> Option<&'static str> {
    let NodeKind::Call { callee, .. } = &ast.nodes[id].kind else {
        return None;
    };
    let NodeKind::Ident { name, .. } = &ast.nodes[*callee].kind else {
        return None;
    };
    if matches!(
        name.as_str(),
        "sorry" | "::sorry" | "std::sorry" | "::std::sorry"
    ) {
        let l = ast.nodes[id].line;
        return ast
            .surface
            .sorry_locs
            .contains(&(l.file_idx, l.line, l.col))
            .then_some("sorry");
    }
    let bare = if let Some(rest) = name.strip_prefix("::std::") {
        rest
    } else if let Some(rest) = name.strip_prefix("::") {
        rest
    } else if let Some(rest) = name.strip_prefix("std::") {
        if shadowed.iter().any(|s| s == "std") {
            return None;
        }
        rest
    } else if shadowed.iter().any(|s| s == name) {
        return None;
    } else {
        name.as_str()
    };
    ["fuzz", "runtime_check"].into_iter().find(|e| bare == *e)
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
        match &ast.nodes[b].kind {
            NodeKind::Block { stmts, tail, .. } => {
                for &st in stmts.iter().chain(tail.iter()) {
                    self.by_sorry(ast, st, errors);
                }
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.by_sorry(ast, *then_b, errors);
                if let Some(eb) = else_b {
                    self.by_sorry(ast, *eb, errors);
                }
            }
            NodeKind::MatchExpr { arms, .. } => {
                for arm in arms {
                    if let Some(ab) = arm.body {
                        self.by_sorry(ast, ab, errors);
                    }
                }
            }
            _ => {
                if evidence(ast, b, self.shadowed) == Some("sorry") {
                    errors.push((b, format!("verified({p}) forbids sorry")));
                }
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

/// Where the evidence call `at` is reported: at the name it reaches, past a
/// leading `::` (language §11.1).
pub(crate) fn evidence_line(ast: &Ast, at: NodeId) -> Line {
    let mut line = ast.nodes[at].line;
    if let NodeKind::Call { callee, .. } = &ast.nodes[at].kind
        && let NodeKind::Ident { name, .. } = &ast.nodes[*callee].kind
        && ast.nodes[*callee].line == line
    {
        if name.starts_with("::std::") {
            line.col += 7;
        } else if name.starts_with("std::") {
            line.col += 5;
        } else if name.starts_with("::") {
            line.col += 2;
        }
    }
    line
}

/// Records, for every block literal in an executable function, the
/// `runtime_check()` and `sorry` evidence its body uses: a
/// `verified(abortfree)` function that calls the block forbids it (proofs
/// §4.1: block literals are judged on their own body).
pub(super) fn record_block_evidence(ast: &mut Ast) {
    let mut found = Vec::new();
    for sf in &ast.functions {
        let Some(body) = sf.body else { continue };
        if sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only {
            continue;
        }
        let shadowed: Vec<String> = sf.generics.iter().map(|g| g.name.clone()).collect();
        find_blocks(ast, body, &shadowed, &mut found);
    }
    ast.surface.block_evidence = found.into_iter().collect();
}

fn find_blocks(
    ast: &Ast,
    id: NodeId,
    shadowed: &[String],
    found: &mut Vec<(NodeId, Vec<(Line, &'static str)>)>,
) {
    match &ast.nodes[id].kind {
        NodeKind::FnDecl(_) => return,
        NodeKind::FunVal { body, .. } => {
            let mut uses = Vec::new();
            block_uses(ast, *body, shadowed, &mut uses);
            if !uses.is_empty() {
                found.push((id, uses));
            }
        }
        _ => {}
    }
    children(ast, id, |c| find_blocks(ast, c, shadowed, found));
}

fn block_uses(ast: &Ast, id: NodeId, shadowed: &[String], uses: &mut Vec<(Line, &'static str)>) {
    let by_blocks: Vec<NodeId> = match &ast.nodes[id].kind {
        NodeKind::FnDecl(_) => return,
        NodeKind::Call { callee, .. } => {
            if super::is_runtime_check_name(&ast.nodes[*callee].kind) {
                uses.push((evidence_line(ast, id), "runtime_check"));
            }
            Vec::new()
        }
        NodeKind::AssertStmt { by_block, .. } => by_block.iter().copied().collect(),
        NodeKind::ProofBy { by_block, .. } => vec![*by_block],
        NodeKind::CalcStmt(steps) => steps.iter().filter_map(|s| s.by_block).collect(),
        _ => Vec::new(),
    };
    for b in by_blocks {
        block_by_sorries(ast, b, shadowed, uses);
    }
    children(ast, id, |c| block_uses(ast, c, shadowed, uses));
}

fn block_by_sorries(
    ast: &Ast,
    b: NodeId,
    shadowed: &[String],
    uses: &mut Vec<(Line, &'static str)>,
) {
    match &ast.nodes[b].kind {
        NodeKind::Block { stmts, tail, .. } => {
            for &st in stmts.iter().chain(tail.iter()) {
                block_by_sorries(ast, st, shadowed, uses);
            }
        }
        NodeKind::IfExpr { then_b, else_b, .. } => {
            block_by_sorries(ast, *then_b, shadowed, uses);
            if let Some(eb) = else_b {
                block_by_sorries(ast, *eb, shadowed, uses);
            }
        }
        NodeKind::MatchExpr { arms, .. } => {
            for arm in arms {
                if let Some(ab) = arm.body {
                    block_by_sorries(ast, ab, shadowed, uses);
                }
            }
        }
        _ => {
            if evidence(ast, b, shadowed) == Some("sorry") {
                uses.push((evidence_line(ast, b), "sorry"));
            }
        }
    }
}
