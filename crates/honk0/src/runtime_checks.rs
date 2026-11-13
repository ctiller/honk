//! `runtime_check()` discharges (proofs §4.1): each one evaluates its
//! decidable obligation at run time where the obligation arises and performs
//! `Check::contract` when it is false (language §9.3). The rest of the proof
//! language is erased; these checks stay (stages §6.1).

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::diag::{Diagnostic, Line};
use crate::runtime_contracts::{decidable, ghost_functions};
use crate::token::TType;

mod evidence;
mod loops;
mod measures;

const CALC_STEP: &str = "runtime_check cannot discharge a calc step: a step is proof, not code";

/// The `runtime_check()` call among a `by` block's statements, if any.
pub(crate) fn runtime_check_in(ast: &Ast, by_block: Option<NodeId>) -> Option<NodeId> {
    let NodeKind::Block { stmts, tail, .. } = &ast.nodes[by_block?].kind else {
        return None;
    };
    stmts.iter().chain(tail.iter()).copied().find(|&s| {
        matches!(&ast.nodes[s].kind, NodeKind::Call { callee, .. }
            if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == "runtime_check"))
    })
}

fn names(ast: &Ast, id: NodeId, what: &[&str]) -> bool {
    if let NodeKind::Ident { name, ns } = &ast.nodes[id].kind
        && ns.is_empty()
        && what.contains(&name.as_str())
    {
        return true;
    }
    let mut found = false;
    children(ast, id, |c| found |= names(ast, c, what));
    found
}

/// The `verified(...)` property among `props` that forbids `runtime_check()`:
/// `proven` or `checkfree` (proofs §4.1, §4.4).
pub(crate) fn forbidding(props: &[String]) -> Option<&'static str> {
    ["proven", "checkfree"]
        .into_iter()
        .find(|p| props.iter().any(|q| q == p))
}

pub(crate) struct Checks<'a> {
    ghosts: HashSet<(String, String)>,
    fields: &'a HashSet<String>,
    /// A twin per callee and calling line, so a failed check reports the
    /// call (language §9.3).
    twins: HashMap<(FnId, usize, usize), FnId>,
    errors: Vec<(NodeId, String)>,
}

impl Checks<'_> {
    /// Whether `expr` can be evaluated at run time; if not, the
    /// `runtime_check()` call `at` is reported.
    pub(crate) fn evaluable(&mut self, ast: &Ast, expr: NodeId, ns: &str, at: NodeId) -> bool {
        if self.decidable(ast, expr, ns) && !names(ast, expr, &["forall", "exists"]) {
            return true;
        }
        let msg = if names(ast, expr, &["forall", "exists"]) {
            "runtime_check needs a decidable obligation: it checks no quantifier at run time"
        } else {
            "runtime_check needs a decidable obligation: a ghost name cannot be evaluated at run time"
        };
        self.errors.push((at, msg.to_owned()));
        false
    }

    /// Whether `expr` names nothing ghost; `old` is entry state a body's
    /// statement cannot read.
    fn decidable(&self, ast: &Ast, expr: NodeId, ns: &str) -> bool {
        decidable(ast, expr, ns, &self.ghosts, self.fields) && !names(ast, expr, &["old"])
    }
}

/// `if !(cond) { contract(msg) }`.
pub(crate) fn check(ast: &mut Ast, cond: NodeId, msg: &str, line: Line) -> NodeId {
    let cond = ast.new_node(
        NodeKind::Unary {
            op: TType::Not,
            expr: cond,
        },
        line,
    );
    let callee = ident(ast, "\u{1f}contract", line);
    let message = ast.new_node(
        NodeKind::StrLit {
            val: msg.as_bytes().to_vec(),
            multiline: false,
        },
        line,
    );
    let call = call(ast, callee, vec![message], line);
    let then_b = block(ast, vec![call], None, line);
    ast.new_node(
        NodeKind::IfExpr {
            cond,
            then_b,
            else_b: None,
        },
        line,
    )
}

pub(crate) fn ident(ast: &mut Ast, name: &str, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::Ident {
            name: name.to_owned(),
            ns: String::new(),
        },
        line,
    )
}

fn call(ast: &mut Ast, callee: NodeId, args: Vec<NodeId>, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::Call {
            callee,
            tyargs: vec![],
            args,
            trailing: None,
        },
        line,
    )
}

/// Registers a function named as `f` plus `suffix` that runs `stmts` and
/// forwards its parameters to `f`; `extra` names a trailing `i64` parameter
/// it takes for `stmts` only.
pub(crate) fn forwarder(
    ast: &mut Ast,
    f: FnId,
    suffix: &str,
    stmts: Vec<NodeId>,
    extra: Option<&str>,
) -> FnId {
    let sf = ast.functions[f].clone();
    let line = sf.line;
    let args = sf
        .params
        .iter()
        .map(|p| ident(ast, &p.name, line))
        .collect();
    let callee = ast.new_node(
        NodeKind::Ident {
            name: sf.name.clone(),
            ns: sf.ns.clone(),
        },
        line,
    );
    let forward = call(ast, callee, args, line);
    let body = block(ast, stmts, Some(forward), line);
    let mut tw = sf.clone();
    tw.name = format!("{}{suffix}", sf.name);
    tw.qname = Ast::qualified_name(&sf.ns, &tw.name);
    tw.cname = String::new();
    tw.dylib = String::new();
    (tw.is_extern, tw.is_export, tw.is_rec) = (false, false, false);
    tw.contracts.clear();
    tw.by_block = None;
    tw.body = Some(body);
    tw.specs.clear();
    for p in &mut tw.params {
        p.default_val = p.default_val.map(|d| clone_tree(ast, d));
    }
    if let Some(name) = extra {
        tw.params.push(Param {
            name: name.to_owned(),
            ty: Some(ast.int_types[IntStorage::I64 as usize]),
            default_val: None,
            is_var: false,
            is_tracked: false,
            line,
        });
    }
    let fid = ast.functions.len();
    ast.functions.push(tw.clone());
    let decl = ast.new_node(NodeKind::FnDecl(fid), line);
    ast.topdecls.push(decl);
    if let Some(n) = ast.namespaces.get_mut(&sf.ns) {
        n.function_map.entry(tw.name).or_default().push(fid);
    }
    fid
}

pub(crate) fn int(ast: &mut Ast, val: i64, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::IntLit {
            val,
            attr: String::new(),
            is_uns: false,
        },
        line,
    )
}

pub(crate) fn binding(ast: &mut Ast, name: &str, init: NodeId, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::VarDecl {
            is_var: false,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![name.to_owned()],
            ns: String::new(),
            ty: None,
            inits: vec![init],
            doc: String::new(),
        },
        line,
    )
}

pub(crate) fn block(ast: &mut Ast, stmts: Vec<NodeId>, tail: Option<NodeId>, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::Block {
            stmts,
            tail,
            broken_at: -1,
        },
        line,
    )
}

impl Checks<'_> {
    /// An `assert`: with `runtime_check()` it checks its predicate; with
    /// other evidence it only narrows, as the checked one does (proofs §4.1).
    fn assert(&mut self, ast: &mut Ast, id: NodeId, ns: &str) {
        let NodeKind::AssertStmt { expr, by_block } = ast.nodes[id].kind else {
            return;
        };
        let line = ast.nodes[id].line;
        let name = match runtime_check_in(ast, by_block) {
            Some(at) if self.evaluable(ast, expr, ns, at) => "\u{1f}assert",
            Some(_) => return,
            None if self.decidable(ast, expr, ns) => "\u{1f}assume",
            None => return,
        };
        let callee = ident(ast, name, line);
        ast.nodes[id].kind = NodeKind::Call {
            callee,
            tyargs: vec![],
            args: vec![expr],
            trailing: None,
        };
    }

    /// `e by { runtime_check(); }`: each call in `e` whose callee has a
    /// `requires` goes through a twin that checks it first, reporting the
    /// call's line.
    fn calls(&mut self, ast: &mut Ast, id: NodeId, ns: &str, at: NodeId) {
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.calls(ast, c, ns, at);
        }
        let NodeKind::Call { callee, .. } = ast.nodes[id].kind else {
            return;
        };
        let (name, qns) = match &ast.nodes[callee].kind {
            NodeKind::Ident { name, ns: q } => (name.clone(), q.clone()),
            NodeKind::Dot { name, .. } => (name.clone(), String::new()),
            _ => return,
        };
        let usens = if qns.is_empty() { ns } else { qns.as_str() };
        let targets = ast.lookup_functions(&name, usens).to_vec();
        if targets.iter().any(|&f| ast.functions[f].is_nested)
            || !targets.iter().any(|&f| {
                ast.functions[f]
                    .contracts
                    .iter()
                    .any(|c| c.kind == ContractKind::Requires)
            })
        {
            return;
        }
        let site = ast.nodes[id].line;
        let suffix = format!("#rc{}_{}", site.file_idx, site.line);
        for &f in &targets {
            let key = (f, site.file_idx, site.line);
            if !self.twins.contains_key(&key) {
                let t = self.twin(ast, f, at, &suffix, site);
                self.twins.insert(key, t);
            }
        }
        match &mut ast.nodes[callee].kind {
            NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => name.push_str(&suffix),
            _ => {}
        }
    }

    /// A function forwarding to `f` after checking `f`'s `requires`, a
    /// failure reported at `site`.
    fn twin(&mut self, ast: &mut Ast, f: FnId, at: NodeId, suffix: &str, site: Line) -> FnId {
        let sf = ast.functions[f].clone();
        let mut stmts = Vec::new();
        for c in &sf.contracts {
            if c.kind == ContractKind::Requires && self.evaluable(ast, c.expr, &sf.ns, at) {
                let cond = clone_tree(ast, c.expr);
                stmts.push(check(ast, cond, "requires contract failed", site));
            }
        }
        forwarder(ast, f, suffix, stmts, None)
    }

    /// `forbid` names the `verified(...)` property forbidding
    /// `runtime_check()` in the function walked (proofs §4.1, §4.4).
    fn walk(&mut self, ast: &mut Ast, id: NodeId, ns: &str, forbid: Option<&str>) {
        match ast.nodes[id].kind.clone() {
            NodeKind::FnDecl(_) => return,
            // A loop contract's `by` proves the contract itself (`loops`).
            NodeKind::ContractStmt(c) => {
                if let NodeKind::ProofBy { by_block, .. } = ast.nodes[c.expr].kind
                    && let Some(at) = runtime_check_in(ast, Some(by_block))
                    && let Some(p) = forbid
                {
                    self.errors
                        .push((at, format!("verified({p}) forbids runtime_check")));
                }
                return;
            }
            // A calc step is proof, not code (proofs §4.1).
            NodeKind::CalcStmt(steps) => {
                for s in &steps {
                    if let Some(at) = runtime_check_in(ast, s.by_block) {
                        self.errors.push((at, CALC_STEP.to_owned()));
                    }
                }
            }
            NodeKind::Call { callee, .. } if forbid.is_some() => {
                if matches!(&ast.nodes[callee].kind, NodeKind::Ident { name, .. } if name == "runtime_check")
                {
                    let p = forbid.unwrap_or_default();
                    self.errors
                        .push((id, format!("verified({p}) forbids runtime_check")));
                }
            }
            NodeKind::ProofBy { expr, by_block } => {
                if let Some(at) = runtime_check_in(ast, Some(by_block)) {
                    self.calls(ast, expr, ns, at);
                }
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.walk(ast, c, ns, forbid);
        }
        self.assert(ast, id, ns);
    }
}

pub fn lower(ast: &mut Ast, fields: &HashSet<String>) {
    let mut checks = Checks {
        ghosts: ghost_functions(ast),
        fields,
        twins: HashMap::new(),
        errors: Vec::new(),
    };
    let nfns = ast.functions.len();
    for fid in 0..nfns {
        checks.forbidden_evidence(ast, fid);
        let sf = &ast.functions[fid];
        let Some(body) = sf.body else { continue };
        if sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only {
            continue;
        }
        let ns = sf.ns.clone();
        let forbid = forbidding(&sf.verified_props);
        // The trailing `by` block is the `ensures`' evidence (proofs §4.1);
        // `forbidden_evidence` reports it under `verified(proven)`.
        if forbid == Some("checkfree")
            && let Some(at) = runtime_check_in(ast, sf.by_block)
        {
            checks
                .errors
                .push((at, "verified(checkfree) forbids runtime_check".to_owned()));
        }
        checks.walk(ast, body, &ns, forbid);
        loops::lower(&mut checks, ast, body, &ns);
    }
    measures::lower(&mut checks, ast, nfns);
    for (at, message) in std::mem::take(&mut checks.errors) {
        let line = ast.nodes[at].line;
        let end = ast.nodes[at].end;
        ast.report(Diagnostic {
            file_idx: line.file_idx,
            line: line.line,
            col: line.col,
            end_line: end.line,
            end_col: end.col,
            message,
            ..Default::default()
        });
    }
}
