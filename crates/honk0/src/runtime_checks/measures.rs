//! A function's `decreases D by { runtime_check(); }` (language §7.8): `D`
//! is checked to be a natural where the function is entered, and each call
//! that may re-enter its cycle goes through a twin of the callee that checks
//! the callee's measure is smaller than the caller's at entry. The cycle is
//! read from the names the bodies call.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::token::TType;

use super::{Checks, binding, check, forwarder, ident, int, runtime_check_in};

const SNAPSHOT: &str = "#honk_measure";
const BOUND: &str = "#honk_bound";

fn leaf(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The names `id` calls, outside nested functions.
fn callees(ast: &Ast, id: NodeId, out: &mut HashSet<String>) {
    match &ast.nodes[id].kind {
        NodeKind::FnDecl(_) => return,
        NodeKind::Call { callee, .. } => match &ast.nodes[*callee].kind {
            NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => {
                out.insert(leaf(name).to_owned());
            }
            _ => {}
        },
        _ => {}
    }
    children(ast, id, |c| callees(ast, c, out));
}

struct Graph {
    calls: Vec<HashSet<String>>,
    by_name: HashMap<String, Vec<FnId>>,
}

impl Graph {
    /// Whether a call of `from` may reach `to`.
    fn reaches(&self, from: FnId, to: FnId) -> bool {
        let mut seen = HashSet::new();
        let mut work = vec![from];
        while let Some(f) = work.pop() {
            if f == to {
                return true;
            }
            if !seen.insert(f) {
                continue;
            }
            for name in &self.calls[f] {
                work.extend(self.by_name.get(name).into_iter().flatten());
            }
        }
        false
    }
}

pub(super) fn lower(checks: &mut Checks, ast: &mut Ast, nfns: usize) {
    let mut measured: HashMap<FnId, NodeId> = HashMap::new();
    for f in 0..nfns {
        let sf = ast.functions[f].clone();
        if sf.body.is_none()
            || sf.is_spec
            || sf.is_proof
            || sf.is_property
            || sf.is_demand
            || sf.is_by_only
        {
            continue;
        }
        let Some(c) = sf
            .contracts
            .iter()
            .find(|c| c.kind == ContractKind::Decreases)
        else {
            continue;
        };
        // Explicit evidence inside a ghost measure is checked even when the
        // measure's own claim has no runtime evidence.
        let value = match ast.nodes[c.expr].kind {
            NodeKind::ProofBy { expr, .. } => expr,
            _ => c.expr,
        };
        let ns = sf.ns.clone();
        let forbid = super::forbidding(&sf.verified_props);
        checks.walk(ast, value, &ns, forbid);
        let NodeKind::ProofBy { expr, by_block } = ast.nodes[c.expr].kind else {
            continue;
        };
        let Some(at) = runtime_check_in(ast, Some(by_block)) else {
            continue;
        };
        if let Some(p) = super::forbidding(&sf.verified_props) {
            checks
                .errors
                .push((at, format!("verified({p}) forbids runtime_check")));
        }
        if checks.evaluable(ast, expr, &ns, at) {
            measured.insert(f, expr);
        }
    }
    if measured.is_empty() {
        return;
    }
    let mut graph = Graph {
        calls: Vec::new(),
        by_name: HashMap::new(),
    };
    for f in 0..nfns {
        let mut names = HashSet::new();
        if let Some(body) = ast.functions[f].body {
            callees(ast, body, &mut names);
        }
        graph.calls.push(names);
        let name = ast.functions[f].name.clone();
        graph.by_name.entry(name).or_default().push(f);
    }
    let mut twins = HashMap::new();
    let mut fns: Vec<_> = measured.keys().copied().collect();
    fns.sort_unstable();
    for f in fns {
        let body = ast.functions[f].body.unwrap();
        let ns = ast.functions[f].ns.clone();
        redirect(ast, body, f, &ns, &measured, &graph, &mut twins);
        let line = ast.nodes[measured[&f]].line;
        let d = clone_tree(ast, measured[&f]);
        let snap = binding(ast, SNAPSHOT, d, line);
        let at = ident(ast, SNAPSHOT, line);
        let zero = int(ast, 0, line);
        let cond = ast.new_node(
            NodeKind::Binary {
                op: TType::GtEq,
                lhs: at,
                rhs: zero,
            },
            line,
        );
        let natural = check(ast, cond, "decreases contract failed", line);
        if let NodeKind::Block { stmts, .. } = &mut ast.nodes[body].kind {
            stmts.splice(0..0, [snap, natural]);
        }
    }
}

/// Sends each call of `f`'s body that may re-enter `f`'s cycle through the
/// callee's measure twin, passing `f`'s measure at entry.
fn redirect(
    ast: &mut Ast,
    id: NodeId,
    f: FnId,
    ns: &str,
    measured: &HashMap<FnId, NodeId>,
    graph: &Graph,
    twins: &mut HashMap<FnId, FnId>,
) {
    if matches!(ast.nodes[id].kind, NodeKind::FnDecl(_)) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, id, |c| kids.push(c));
    for c in kids {
        redirect(ast, c, f, ns, measured, graph, twins);
    }
    let NodeKind::Call { callee, .. } = ast.nodes[id].kind else {
        return;
    };
    let (name, qns) = match &ast.nodes[callee].kind {
        NodeKind::Ident { name, ns: q } => (name.clone(), q.clone()),
        NodeKind::Dot { name, .. } => (name.clone(), String::new()),
        _ => return,
    };
    let targets = ast
        .lookup_functions(&name, if qns.is_empty() { ns } else { &qns })
        .to_vec();
    if !targets
        .iter()
        .any(|t| measured.contains_key(t) && graph.reaches(*t, f))
    {
        return;
    }
    for &t in &targets {
        if twins.contains_key(&t) {
            continue;
        }
        let mut stmts = Vec::new();
        if let Some(&d) = measured.get(&t) {
            let line = ast.nodes[d].line;
            let measure = clone_tree(ast, d);
            let bound = ident(ast, BOUND, line);
            let cond = ast.new_node(
                NodeKind::Binary {
                    op: TType::Lt,
                    lhs: measure,
                    rhs: bound,
                },
                line,
            );
            stmts.push(check(ast, cond, "decreases contract failed", line));
        }
        let tw = forwarder(ast, t, "#dec", stmts, Some(BOUND));
        twins.insert(t, tw);
    }
    let snapshot = ident(ast, SNAPSHOT, ast.nodes[id].line);
    match &mut ast.nodes[callee].kind {
        NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => name.push_str("#dec"),
        _ => {}
    }
    if let NodeKind::Call { args, .. } = &mut ast.nodes[id].kind {
        args.push(snapshot);
    }
}
