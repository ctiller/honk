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

mod arguments;
mod evidence;
mod loops;
mod measures;
mod refinements;
mod scope;

/// A harmless placeholder whose diagnostic follows cloning and typed reachability.
fn deferred_error(ast: &mut Ast, at: NodeId, message: String) -> NodeId {
    let node = ast.new_node(NodeKind::BoolLit(false), evidence::evidence_line(ast, at));
    ast.surface.runtime_eligibility.insert(node, message);
    node
}

const CALC_STEP: &str = "runtime_check cannot discharge a calc step: a step is proof, not code";

/// The `runtime_check()` call among a `by` block's statements, if any.
pub(crate) fn runtime_check_in(ast: &Ast, by_block: Option<NodeId>) -> Option<NodeId> {
    let NodeKind::Block { stmts, tail, .. } = &ast.nodes[by_block?].kind else {
        return None;
    };
    stmts.iter().chain(tail.iter()).copied().find(|&s| {
        matches!(&ast.nodes[s].kind, NodeKind::Call { callee, .. }
            if is_runtime_check_name(ast, *callee))
    })
}

/// Resolve lexical and namespace declarations before recognizing builtin evidence.
pub(crate) fn is_runtime_check_name(ast: &Ast, callee: NodeId) -> bool {
    let NodeKind::Ident { name, ns } = &ast.nodes[callee].kind else {
        return false;
    };
    matches!(
        name.as_str(),
        "runtime_check" | "::runtime_check" | "std::runtime_check" | "::std::runtime_check"
    ) && !ast
        .surface
        .runtime_check_shadows
        .contains(&crate::clone::origin_of(ast, callee))
        && ast
            .lookup_kind(name, ns, ast.std_at(ast.nodes[callee].line))
            .is_none()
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
/// `proven` or `abortfree` (proofs §4.1, §4.4).
pub(crate) fn forbidding(props: &[String]) -> Option<&'static str> {
    ["proven", "abortfree"]
        .into_iter()
        .find(|p| props.iter().any(|q| q == p))
}

pub(crate) struct Checks<'a> {
    ghosts: HashSet<(String, String)>,
    /// The ghost functions a check cannot run: a spec function with a
    /// body runs, exactly (proofs §4.6).
    unrunnable: HashSet<(String, String)>,
    fields: &'a HashSet<String>,
    /// A twin per callee and calling line, so a failed check reports the
    /// call (language §9.3).
    twins: HashMap<(FnId, usize, usize), FnId>,
    errors: Vec<(NodeId, String)>,
    typed: bool,
}

impl Checks<'_> {
    /// Whether `expr` can be evaluated at run time; if not, the
    /// `runtime_check()` call `at` is reported.
    pub(crate) fn evaluable(&mut self, ast: &Ast, expr: NodeId, ns: &str, at: NodeId) -> bool {
        if decidable(ast, expr, ns, &self.unrunnable, self.fields)
            && !names(ast, expr, &["old", "forall", "exists"])
        {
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
    mut stmts: Vec<NodeId>,
    extra: Option<&str>,
) -> FnId {
    let sf = ast.functions[f].clone();
    let line = sf.line;
    let args = sf.params.iter().map(|p| forward(ast, p, line)).collect();
    let callee = ast.new_node(
        NodeKind::Ident {
            name: sf.name.clone(),
            ns: sf.ns.clone(),
        },
        line,
    );
    let forward = call(ast, callee, args, line);
    // Forward every result, including a valueless call, as `become` does.
    let ret = ast.new_node(
        NodeKind::Return {
            vals: vec![forward],
            from: "#become".to_owned(),
            ns: String::new(),
        },
        line,
    );
    stmts.push(ret);
    let body = block(ast, stmts, None, line);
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

/// Parameter `p` named as an argument forwarding it; a variable-length
/// array taken by value is passed on as `copy(p)`: it is not copied
/// implicitly (language §4.1).
fn forward(ast: &mut Ast, p: &Param, line: Line) -> NodeId {
    let arg = ident(ast, &p.name, line);
    let Some(mut t) = p.ty else { return arg };
    let excl = ast.types[t].excl;
    while let TypeKind::Refined { base, .. } = ast.types[t].kind {
        t = base;
    }
    match ast.types[t].kind {
        TypeKind::Array { akind, .. } if akind != crate::token::ArrayKind::Fixed && !excl => {
            let callee = ident(ast, "copy", line);
            call(ast, callee, vec![arg], line)
        }
        _ => arg,
    }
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
        if matches!(
            ast.nodes[id].kind,
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } | NodeKind::ProofBy { .. }
        ) {
            return;
        }
        if let NodeKind::AssertStmt { expr, .. } = ast.nodes[id].kind {
            self.calls(ast, expr, ns, at);
            return;
        }
        if let NodeKind::ContractStmt(contract) = &ast.nodes[id].kind {
            let expr = match ast.nodes[contract.expr].kind {
                NodeKind::ProofBy { expr, .. } => expr,
                _ => contract.expr,
            };
            self.calls(ast, expr, ns, at);
            return;
        }
        if let NodeKind::WithExpr {
            handler_args, body, ..
        } = ast.nodes[id].kind.clone()
        {
            for arg in handler_args {
                self.calls(ast, arg, ns, at);
            }
            self.calls(ast, body, ns, at);
            return;
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.calls(ast, c, ns, at);
        }
        self.call_site(ast, id, ns, at);
    }

    /// Call `id` runs through its callee's twin when that has a `requires`
    /// or a refined parameter, the checks' evidence at `at`.
    fn call_site(&mut self, ast: &mut Ast, id: NodeId, ns: &str, at: NodeId) {
        let NodeKind::Call { callee, .. } = ast.nodes[id].kind else {
            return;
        };
        if ast.surface.fliterals.contains(&id) {
            return; // (an interpolated literal's `str`: parser/fstr.rs)
        }
        let (name, qns) = match &ast.nodes[callee].kind {
            NodeKind::Ident { name, ns: q } => (name.clone(), q.clone()),
            NodeKind::Dot { name, .. } => (name.clone(), String::new()),
            _ => return,
        };
        let usens = if qns.is_empty() { ns } else { qns.as_str() };
        let targets = ast.lookup_functions(&name, usens).to_vec();
        if targets.iter().any(|&f| ast.functions[f].is_nested)
            || !targets.iter().any(|&f| {
                arguments::has_parameters(ast, f)
                    || ast.functions[f]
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
        let mut stmts = arguments::checks(self, ast, f, at, site);
        for c in &sf.contracts {
            if c.kind == ContractKind::Requires && self.evaluable(ast, c.expr, &sf.ns, at) {
                let cond = clone_tree(ast, c.expr);
                stmts.push(check(ast, cond, "requires contract failed", site));
            }
        }
        let twin = forwarder(ast, f, suffix, stmts, None);
        arguments::unrefine_formals(ast, twin);
        if ast.surface.refined_params.contains(&f) {
            ast.surface.refined_params.insert(twin);
        }
        twin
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
                // The claim's proof does not cover computing its predicate.
                // Predicate-local proofs still lower before loop checks copy it.
                let expr = match ast.nodes[c.expr].kind {
                    NodeKind::ProofBy { expr, .. } => expr,
                    _ => c.expr,
                };
                let typed = self.typed;
                self.typed = false;
                if let NodeKind::ProofBy { by_block, .. } = ast.nodes[c.expr].kind {
                    self.walk(ast, by_block, ns, forbid);
                }
                self.walk(ast, expr, ns, forbid);
                self.typed = typed;
                return;
            }
            // A calc step is proof, not code (proofs §4.1), and so is the
            // evidence before its `;` (language §14.1).
            NodeKind::CalcStmt(steps) => {
                for s in &steps {
                    let before = match ast.nodes[s.rhs].kind {
                        NodeKind::ProofBy { by_block, .. } => Some(by_block),
                        _ => None,
                    };
                    let rc = runtime_check_in(ast, before);
                    if let Some(at) = rc.or_else(|| runtime_check_in(ast, s.by_block)) {
                        if self.typed {
                            let error = deferred_error(ast, at, CALC_STEP.to_owned());
                            ast.nodes[id] = ast.nodes[error].clone();
                            ast.surface
                                .runtime_eligibility
                                .insert(id, CALC_STEP.to_owned());
                            return;
                        }
                        self.errors.push((at, CALC_STEP.to_owned()));
                    }
                }
            }
            NodeKind::ProofBy { expr, by_block } => {
                if let Some(at) = runtime_check_in(ast, Some(by_block)) {
                    if !ast.surface.stmt_evid.contains(&by_block) {
                        self.calls(ast, expr, ns, at);
                    } else if crate::erase_proofs::is_discharge_call(ast, expr) {
                        // Statement evidence covers the statement's own
                        // operation only (proofs §4.8).
                        self.call_site(ast, expr, ns, at);
                    }
                }
            }
            // Evidence on an argument covers converting it to its parameter
            // (proofs §4.8).
            NodeKind::Call {
                callee, ref args, ..
            } => {
                if let Some(p) = forbid
                    && is_runtime_check_name(ast, callee)
                {
                    self.errors
                        .push((id, format!("verified({p}) forbids runtime_check")));
                }
                let rc = args.iter().find_map(|&a| match ast.nodes[a].kind {
                    NodeKind::ProofBy { by_block, .. } => runtime_check_in(ast, Some(by_block)),
                    _ => None,
                });
                if let Some(at) = rc {
                    self.call_site(ast, id, ns, at);
                }
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            let typed = self.typed;
            let proof = match &ast.nodes[id].kind {
                NodeKind::ProofBy { by_block, .. } => *by_block == c,
                NodeKind::AssertStmt { .. } | NodeKind::ContractStmt(_) | NodeKind::CalcStmt(_) => {
                    true
                }
                _ => false,
            };
            self.typed &= !proof;
            self.walk(ast, c, ns, forbid);
            self.typed = typed;
        }
        self.assert(ast, id, ns);
    }

    fn invariants(
        &self,
        ast: &mut Ast,
        id: NodeId,
        int_vars: &mut HashSet<String>,
        arr_vars: &mut HashSet<String>,
    ) {
        use crate::runtime_contracts::{assumable_cond, assumable_term, is_arr_type, is_i64_type};
        match ast.nodes[id].kind.clone() {
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
            NodeKind::ContractStmt(c) => {
                if c.kind == ContractKind::Invariant {
                    let (expr, by_block) = match ast.nodes[c.expr].kind {
                        NodeKind::ProofBy { expr, by_block } => (expr, Some(by_block)),
                        _ => (c.expr, None),
                    };
                    if runtime_check_in(ast, by_block).is_none()
                        && assumable_cond(ast, expr, int_vars, arr_vars)
                    {
                        let line = ast.nodes[id].line;
                        let expr = clone_tree(ast, expr);
                        let callee = ident(ast, "\u{1f}assume", line);
                        ast.nodes[id].kind = NodeKind::Call {
                            callee,
                            tyargs: vec![],
                            args: vec![expr],
                            trailing: None,
                        };
                        ast.nodes[id].implicit = true;
                    }
                }
                return;
            }
            NodeKind::Block { stmts, tail, .. } => {
                let (saved_i, saved_a) = (int_vars.clone(), arr_vars.clone());
                for s in stmts {
                    self.invariants(ast, s, int_vars, arr_vars);
                    if let NodeKind::VarDecl {
                        by_ref,
                        names,
                        ty,
                        inits,
                        ..
                    } = &ast.nodes[s].kind
                    {
                        let (by_ref, names, ty, inits) =
                            (*by_ref, names.clone(), *ty, inits.clone());
                        for n in &names {
                            int_vars.remove(n);
                            arr_vars.remove(n);
                        }
                        if !by_ref && names.len() == 1 {
                            if is_i64_type(ast, ty)
                                || (ty.is_none()
                                    && inits.len() == 1
                                    && assumable_term(ast, inits[0], int_vars, arr_vars))
                            {
                                int_vars.insert(names[0].clone());
                            } else if is_arr_type(ast, ty) {
                                arr_vars.insert(names[0].clone());
                            }
                        }
                    }
                }
                if let Some(t) = tail {
                    self.invariants(ast, t, int_vars, arr_vars);
                }
                *int_vars = saved_i;
                *arr_vars = saved_a;
                return;
            }
            NodeKind::ForLoop {
                var,
                idx_var,
                var_type,
                idx_type,
                iter,
                body,
                ..
            } => {
                self.invariants(ast, iter, int_vars, arr_vars);
                let (saved_i, saved_a) = (int_vars.clone(), arr_vars.clone());
                if !var.is_empty() {
                    int_vars.remove(&var);
                    arr_vars.remove(&var);
                    if matches!(ast.nodes[iter].kind, NodeKind::RangeExpr { .. })
                        && (var_type.is_none() || is_i64_type(ast, var_type))
                    {
                        int_vars.insert(var);
                    }
                }
                if !idx_var.is_empty() {
                    int_vars.remove(&idx_var);
                    arr_vars.remove(&idx_var);
                    if idx_type.is_none() || is_i64_type(ast, idx_type) {
                        int_vars.insert(idx_var);
                    }
                }
                self.invariants(ast, body, int_vars, arr_vars);
                *int_vars = saved_i;
                *arr_vars = saved_a;
                return;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.invariants(ast, c, int_vars, arr_vars);
        }
    }
}

pub fn lower(ast: &mut Ast, fields: &HashSet<String>) {
    let mut checks = Checks {
        ghosts: ghost_functions(ast),
        unrunnable: {
            let runs: HashSet<(String, String)> = (ast.functions.iter())
                .filter(|f| f.is_spec && f.body.is_some() && f.generics.is_empty())
                .map(|f| (f.ns.clone(), f.name.clone()))
                .collect();
            ghost_functions(ast).difference(&runs).cloned().collect()
        },
        fields,
        twins: HashMap::new(),
        errors: Vec::new(),
        typed: false,
    };
    arguments::record_refined(ast);
    scope::inherit(ast);
    refinements::lower(&mut checks, ast);
    evidence::record_block_evidence(ast);
    let nfns = ast.functions.len();
    // Lower explicit predicate-local checks before any checked-call twin or
    // entry/exit contract snapshot copies these expressions. This does not
    // change which contracts execute, or grant their own proof to prerequisites.
    for fid in 0..nfns {
        let sf = ast.functions[fid].clone();
        let ghost = sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only;
        let forbid = forbidding(&sf.verified_props);
        if ghost && let Some(body) = sf.body {
            checks.walk(ast, body, &sf.ns, forbid);
        }
        if let Some(by) = sf.by_block {
            checks.walk(ast, by, &sf.ns, forbid);
        }
        for c in &sf.contracts {
            if ghost || matches!(c.kind, ContractKind::Requires | ContractKind::Ensures) {
                checks.walk(ast, c.expr, &sf.ns, forbid);
            } else if let NodeKind::ProofBy { by_block, .. } = ast.nodes[c.expr].kind {
                checks.walk(ast, by_block, &sf.ns, forbid);
            }
        }
    }
    checks.typed = true;
    for handler in ast.handlers.clone() {
        for member in handler.members {
            checks.walk(ast, member.body, &handler.ns, None);
        }
    }
    for global in ast.globals.clone() {
        let ns = match &ast.nodes[global].kind {
            NodeKind::VarDecl { ns, .. } => ns.clone(),
            _ => String::new(),
        };
        checks.walk(ast, global, &ns, None);
    }
    checks.typed = false;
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
        if forbid == Some("abortfree")
            && let Some(at) = runtime_check_in(ast, sf.by_block)
        {
            checks
                .errors
                .push((at, "verified(abortfree) forbids runtime_check".to_owned()));
        }
        checks.typed = true;
        checks.walk(ast, body, &ns, forbid);
        checks.typed = false;
        loops::lower(&mut checks, ast, body, &ns);
        let (mut iv, mut av) = crate::runtime_contracts::param_scope(ast, &ast.functions[fid]);
        let body = ast.functions[fid].body.unwrap();
        checks.invariants(ast, body, &mut iv, &mut av);
    }
    measures::lower(&mut checks, ast, nfns);
    for (at, message) in std::mem::take(&mut checks.errors) {
        let line = evidence::evidence_line(ast, at);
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
