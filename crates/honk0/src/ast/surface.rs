//! Side tables for the current surface (capabilities, programs, literals)
//! that honk0 maps onto its older core.

use std::collections::{HashMap, HashSet};

use super::{EffectRef, FnId, NodeId, TypeId};

#[derive(Debug, Clone)]
pub struct CapabilityOp {
    pub name: String,
    /// The capability's qualified name.
    pub effect: String,
    pub args: Vec<TypeId>,
}

#[derive(Debug, Clone)]
pub struct PoolInstallation {
    /// The specialization installing it; None in a global initializer.
    pub spec: Option<super::FnSpecId>,
    pub bindings: Vec<(super::VarDefId, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Surface {
    /// The explicit generic arguments of calls, which may name functions
    /// (§7.6).
    pub call_tyargs: HashSet<super::TypeId>,
    /// By function and parameter: the function returning that parameter's
    /// default, for a default that may recur (§7.1, §7.8).
    pub default_thunks: HashMap<(FnId, usize), FnId>,
    /// Lexical function bindings of source identifiers, before handler copying.
    pub local_functions: HashMap<NodeId, Vec<FnId>>,
    /// Lexical declarations hiding runtime_check, independent of call specialization.
    pub runtime_check_shadows: HashSet<NodeId>,
    /// Eligibility errors emitted only if typechecking reaches the generated check.
    pub runtime_eligibility: HashMap<NodeId, String>,
    /// The source declaration of a syntactic function copy.
    pub function_sources: HashMap<FnId, FnId>,
    /// Namespace-level return targets before specialization removes their names.
    /// Keyed by the source return node; lexical nested functions still take precedence.
    pub return_targets: HashMap<NodeId, Vec<FnId>>,
    /// Where each `with` writes its handler's or capability's name.
    pub with_name_at: HashMap<super::NodeId, super::Line>,
    /// The `str` calls that interpolated literals parse to.
    pub fliterals: HashSet<NodeId>,
    /// By the call's own position: where the interpolated literal of a
    /// `print`/`format` call starts; the
    /// call takes its parts, so the literal itself is gone.
    pub fliteral_at: HashMap<super::Line, super::Line>,
    /// By an interpolated literal's own position: where the method call
    /// `out.format(f"…")` taking it starts.
    pub format_call_at: HashMap<super::Line, super::Line>,
    /// Where a relative reference type's `in pool` names its pool.
    pub pool_at: HashMap<super::TypeId, super::Line>,
    /// Typed functions containing linear-owner accesses.
    pub resource_borrow_functions: HashSet<super::FnSpecId>,
    /// Where each name of a declaration is written.
    pub decl_names_at: HashMap<NodeId, Vec<super::Line>>,
    /// A local declaration's `<T>` captures (language §4.4): the index of
    /// the name each follows and the type name it binds to that name's type,
    /// by the declaration's position.
    pub decl_type_caps: HashMap<super::Line, Vec<(usize, String)>>,
    /// Where a declaration's `: type` annotation starts, by the declaration's own position.
    pub decl_type_at: HashMap<super::Line, super::Line>,
    /// Functions declared `program` (language §11.3), with their `stack(n)`.
    pub programs: HashMap<FnId, Option<NodeId>>,
    /// Where each `program` declaration starts (its keyword).
    pub program_at: HashMap<FnId, super::Line>,
    /// The instance name `g` of `with g = H(...)` (effects §3.7).
    pub with_instances: HashMap<NodeId, String>,
    /// A capability made for one instance only to keep its name its own
    /// (`C__iK`), and the capability it stands for: its handler also
    /// handles that capability for the region (effects §3.7).
    pub cap_alias: HashMap<String, String>,
    /// `program main`'s `args` parameter and the statements generated to
    /// bind it.
    pub main_args: HashMap<FnId, (super::Param, Vec<NodeId>)>,
    /// The synthesized program-handle source, once read.
    pub synthetic: Option<String>,
    /// Source index assigned by the loader to generated program-handle code.
    pub synthetic_file: Option<usize>,
    /// Internal names and how diagnostics show them (`__i0_nodes` is
    /// `g.nodes`).
    pub display: Vec<(String, String)>,
    /// A specialization of a generic function, by its id: the instance it
    /// was made for and the name the source gives that instance parameter,
    /// which diagnostics inside it use.
    pub fn_inst: HashMap<String, (usize, String)>,
    /// A handler parameter that `with g = H(...)` declares as a local, by
    /// where and under what name: shown as `g.name`.
    pub local_display: HashMap<(super::Line, String), String>,
    /// The callee spelling before an instance operation replaces it with a
    /// generated function name. Keying by node keeps distinct installations
    /// and generic capability arguments separate in source diagnostics.
    pub written_callee: HashMap<NodeId, String>,
    /// A pool its handler borrows (effects §3.7), by the region's
    /// reference to it: the global that index types name for it, which
    /// codegen keeps as a reference the region binds (`__i0_nodes__b` binds
    /// `__i0_nodes`).
    pub borrowed_pools: HashMap<String, String>,
    /// The ambient capability each region-bound pool slot belongs to.
    pub pool_capabilities: HashMap<String, String>,
    /// Outer bindings to judge at a handler installation after specialization.
    pub pool_installations: HashMap<NodeId, PoolInstallation>,
    /// Defaults written out at a call (their copy), and that call.
    pub spelled_defaults: Vec<(NodeId, NodeId)>,
    /// For a rendering call (`print`, `str`, `format`) inside a `with`:
    /// the copies of the `format` overloads bound to its handlers, which
    /// it renders with in place of the originals (language §3.7).
    pub render_copies: HashMap<NodeId, Vec<FnId>>,
    /// The same, by the function the rendering call is in, for the calls
    /// rendering synthesizes.
    pub render_copies_in: HashMap<FnId, Vec<FnId>>,
    /// Capability member candidates at each callee node (effects §3.1).
    pub bare_ops: HashMap<NodeId, Vec<CapabilityOp>>,
    /// Reference types declared `append` (language §9.6).
    pub append_refs: HashSet<super::TypeId>,
    /// Temporaries passed to a const reference parameter: the call
    /// materializes each for the reference to name (§9.2).
    pub temp_refs: HashSet<NodeId>,
    /// A handler's body for a checkfree member, by its function's name:
    /// how diagnostics name it (`Arena's body for Table::at`).
    pub checkfree_bodies: HashMap<String, String>,
    /// The `runtime_check()` and `sorry` evidence each block literal's body
    /// uses, by its FunVal node: a `verified(abortfree)` function calling
    /// the block forbids it (proofs §4.1, block literals judged on their own
    /// body).
    pub block_evidence: HashMap<NodeId, Vec<(super::Line, &'static str)>>,
    /// The bodies of block literals a `verified(abortfree)` function calls,
    /// written outside one: the function and the body's first and last
    /// positions. Their bounds checks are judged as the function's (§10.5).
    pub checkfree_blocks: Vec<(super::FnId, super::Line, super::Line)>,
    /// The `with` regions whose tail and unwind values are all literals, by
    /// their functions' names: they adapt to their destination (§6.4).
    pub lit_regions: HashSet<String>,
    /// The functions handling a capability member whose `ensures` does not
    /// constant-evaluate to `false`, by name: a call of one is assumed to
    /// resume, whatever its body does (language §7.3).
    pub resuming_ops: HashSet<String>,
    /// The catch regions (`with Abort` / `with Check`, effects §3.3), by
    /// their functions' names: whether each handles Check (else Abort).
    pub catch_regions: HashMap<String, bool>,
    /// A catch region's handler members' functions, by name: the region's.
    pub catch_handlers: HashMap<String, String>,
    /// The names erased proof code reads (§4.4: a read before assignment is
    /// an error there too), by the node standing where it was: the node a
    /// `by` was attached to, or an empty block in an erased statement's
    /// place. Each is the read's identifier node.
    pub ghost_reads: HashMap<NodeId, Vec<NodeId>>,
    /// The locals a `with` binds a named handler's parameters to, by the
    /// `with`'s position and the name: parameters, which infer their
    /// rights (§9.7).
    pub handler_params: HashSet<(super::Line, String)>,
    /// Each instance's capability, by the instance's name (`st` → `Store`).
    pub inst_caps: HashMap<String, String>,
    /// The capabilities each function's row names bare, not through an
    /// instance or a generic, by the function's name: kept from before
    /// rows are lowered.
    pub bare_rows: HashMap<String, Vec<String>>,
    /// The generic capability instantiations each written row names
    /// (`Count<T>` as `("Count", [T])`), by function: kept from before rows
    /// are lowered, to bound the instantiations its body reaches through
    /// its row (effects §3.1).
    pub written_rows: HashMap<FnId, Vec<(String, Vec<TypeId>)>>,
    /// Each global's initializer as written: where it starts, and whether
    /// evaluating it may fail (language §11.1).
    pub global_inits: HashMap<NodeId, (crate::diag::Line, bool)>,
    /// Errors found while parsing that belong to the typecheck phase.
    pub deferred: Vec<(crate::diag::Line, String)>,
    /// Atomic globals (language §11.1), by qualified name.
    pub atomics: HashSet<String>,
    /// Capability groups (`capability Os = { ... };`), by qualified name.
    pub groups: HashMap<String, Vec<EffectRef>>,
    /// Parameter lifetime label (`'a`) written on a type (§9.7).
    pub type_lifetime: HashMap<super::TypeId, String>,
    /// Pairs `(fn_id, 'a, 'b)` where `'a >= 'b` holds on `fn_id` (§9.7).
    pub fn_lifetime_outlives: HashSet<(super::FnId, String, String)>,
    /// Raw `(file_idx, line, col)` locations of genuine `sorry` evidence calls in `by` blocks.
    pub sorry_locs: HashSet<(usize, usize, usize)>,
    /// Written `sorry` evidence calls in `by` blocks, with their position and reason (§7.2).
    pub sorry_warnings: Vec<(crate::diag::Line, String)>,
    /// The `by` blocks of statement evidence (proofs §4.8).
    pub stmt_evid: HashSet<NodeId>,
    /// Each node a `by` or mark was erased from, and that `by` block, for
    /// the evidence judge after typing (proofs §4.8).
    pub evidence_of: HashMap<NodeId, NodeId>,
    /// The functions a refined, limited-array, untyped or generic parameter
    /// may make an argument's conversion oblige, kept from before
    /// refinements are erased, with their checking twins.
    pub refined_params: HashSet<FnId>,
    /// The functions with neither a `requires` nor a `decreases`, kept from
    /// before contracts are erased: a call of one raises no obligation of
    /// its own for evidence to cover.
    pub quiet_calls: HashSet<FnId>,
    /// The function a `return … from` (keyed by its origin node) returns from.
    pub return_from: HashMap<NodeId, FnId>,
    /// The functions with one result, of a type converting to which has no
    /// obligation: neither refined nor a limited array.
    pub free_results: HashSet<FnId>,
    /// The types that were refinements before they were erased.
    pub refined_types: HashSet<TypeId>,
    /// The structs declaring an invariant, kept from before invariants are
    /// erased.
    pub invariant_structs: HashSet<super::StructId>,
}

impl Surface {
    pub fn drop_since(&mut self, nodes_len: usize) {
        self.runtime_check_shadows.retain(|&n| n < nodes_len);
        self.runtime_eligibility.retain(|&n, _| n < nodes_len);
        self.local_functions.retain(|&n, _| n < nodes_len);
        self.return_targets.retain(|&n, _| n < nodes_len);
        self.return_from.retain(|&n, _| n < nodes_len);
        self.fliterals.retain(|&n| n < nodes_len);
        self.with_instances.retain(|&n, _| n < nodes_len);
        self.bare_ops.retain(|&n, _| n < nodes_len);
        self.written_callee.retain(|&n, _| n < nodes_len);
        self.ghost_reads.retain(|&n, _| n < nodes_len);
        self.stmt_evid.retain(|&n| n < nodes_len);
        self.evidence_of.retain(|&n, _| n < nodes_len);
    }
}

/// An atomic's methods (language §11.1) as the prelude's helpers over the
/// variable honk0 keeps it in: `a.load()` is `platform::atomic_load(a)`,
/// `a.add(v)` is `platform::atomic_add(a, v, "a")`, and so on.
pub fn lower_atomics(ast: &mut super::Ast) {
    use super::NodeKind;
    if ast.surface.atomics.is_empty() {
        return;
    }
    if atomic_misuse(ast) {
        return;
    }
    for n in 0..ast.nodes.len() {
        let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind else {
            continue;
        };
        let (callee, args) = (*callee, args.clone());
        let NodeKind::Dot {
            obj, name: method, ..
        } = &ast.nodes[callee].kind
        else {
            continue;
        };
        let (obj, method) = (*obj, method.clone());
        let NodeKind::Ident { name, ns } = &ast.nodes[obj].kind else {
            continue;
        };
        let (leaf, q_ns, _) = super::split_name(name, ns);
        let q = super::Ast::qualified_name(q_ns, leaf);
        if !ast.surface.atomics.contains(&q) && !ast.surface.atomics.contains(leaf) {
            continue;
        }
        let leaf = leaf.to_string();
        let helper = match method.as_str() {
            "load" if args.is_empty() => "atomic_load",
            "store" => "atomic_store",
            "add" => "atomic_add",
            "exchange" => "atomic_exchange",
            "compare_exchange" => "atomic_compare_exchange",
            _ => continue,
        };
        ast.nodes[callee].kind = NodeKind::Ident {
            name: helper.to_string(),
            ns: "platform".to_string(),
        };
        let name_lit = ast.new_node(
            NodeKind::StrLit {
                val: leaf.as_bytes().to_vec(),
                multiline: false,
            },
            ast.nodes[n].line,
        );
        if let NodeKind::Call { args, .. } = &mut ast.nodes[n].kind {
            args.insert(0, obj);
            if helper != "atomic_load" {
                args.push(name_lit);
            }
        }
    }
}

/// Each row's capability groups replaced by their members (effects §3.1).
pub fn expand_groups(ast: &mut super::Ast) {
    if ast.surface.groups.is_empty() {
        return;
    }
    let groups = ast.surface.groups.clone();
    fn expand(
        groups: &HashMap<String, Vec<EffectRef>>,
        row: &[EffectRef],
        depth: usize,
    ) -> Vec<EffectRef> {
        let mut out = Vec::new();
        for e in row {
            let q = super::Ast::qualified_name(&e.ns, &e.name);
            match groups.get(&q) {
                Some(members) if depth < 16 => out.extend(expand(groups, members, depth + 1)),
                _ => out.push(e.clone()),
            }
        }
        out
    }
    for f in 0..ast.functions.len() {
        if ast.functions[f].effects.is_empty() {
            continue;
        }
        let row = expand(&groups, &ast.functions[f].effects, 0);
        ast.functions[f].effects = row;
    }
}

/// A diagnostic's text with honk0's internal names shown as the source
/// writes them: `__program_p` is `Program<p>`, `platform::Unit` is `()`.
/// A shrinking call meeting a live borrow, in the one wording the cases
/// use (language §5.1): `cannot call f, which shrinks X while V (bound at
/// …) is still used: …` reads `cannot call f: it shrinks X while V is still
/// used: …`.
fn canonical_shrink(msg: &str) -> Option<String> {
    let rest = msg.strip_prefix("cannot call ")?;
    let (name, what) = rest.split_once(", which ")?;
    let (verb, after) = what
        .strip_prefix("shrinks ")
        .map(|a| ("shrinks", a))
        .or_else(|| what.strip_prefix("may shrink ").map(|a| ("may shrink", a)))?;
    let (array, tail) = after.split_once(" while ")?;
    if array.contains(':') || array.contains(' ') {
        return None;
    }
    let (v, mut tail) = tail.split_once(' ')?;
    if let Some(t) = tail.strip_prefix("(bound at ")
        && let Some((_, t)) = t.split_once(") ")
    {
        tail = t;
    }
    let tail = tail.strip_prefix("is still used")?;
    if let Some(detail) = tail.strip_prefix(": ") {
        let section = detail.rfind(" (§").map_or("", |i| &detail[i..]);
        return Some(format!(
            "cannot call {name}: it {verb} {array} while {v} is still used, and {v} may refer into {array}{section}"
        ));
    }
    Some(format!(
        "cannot call {name}: it {verb} {array} while {v} is still used{tail}"
    ))
}

pub fn display_names(msg: &str, table: &[(String, String)]) -> String {
    let msg = &canonical_shrink(msg).unwrap_or_else(|| msg.to_string());
    let mut out = msg
        .replace("platform::Unit", "()")
        .replace("platform::Result", "Result");
    if out.contains("__i") || out.contains("__pool") || out.contains("__honk_op_") {
        let mut t: Vec<&(String, String)> = table.iter().collect();
        t.sort_by_key(|e| std::cmp::Reverse(e.0.len()));
        for (from, to) in t {
            out = out.replace(from.as_str(), to);
        }
    }
    while let Some(i) = out.find("__with") {
        let digits = out[i + "__with".len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        if digits == 0 {
            break;
        }
        out.replace_range(i..i + "__with".len() + digits, "");
    }
    while let Some(i) = out.find("__program_") {
        let rest = &out[i + "__program_".len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (name, tail) = rest.split_at(end);
        let shown = match name.strip_suffix("_build") {
            Some(p) => format!("{p}.build"),
            None => format!("Program<{name}>"),
        };
        out = format!("{}{shown}{tail}", &out[..i]);
    }
    out
}

/// An atomic holds an integer scalar or `bool`, and is used only through
/// its methods (language §11.1).
fn atomic_misuse(ast: &mut super::Ast) -> bool {
    use super::{NodeKind, TypeKind};
    let report = |ast: &mut super::Ast, l: crate::diag::Line, msg: String| {
        ast.report(crate::diag::Diagnostic::new(l.file_idx, l.line, l.col, msg));
        true
    };
    for g in ast.globals.clone() {
        let NodeKind::VarDecl {
            names,
            ns,
            ty: Some(t),
            ..
        } = &ast.nodes[g].kind
        else {
            continue;
        };
        let q = super::Ast::qualified_name(ns, &names[0]);
        if !ast.surface.atomics.contains(&q) {
            continue;
        }
        let scalar = matches!(
            ast.types[*t].kind,
            TypeKind::PrimInt(_) | TypeKind::PrimBool
        );
        if !scalar {
            let mut ts = String::new();
            crate::dump::dump_type(ast, *t, &mut ts, usize::MAX);
            let l = ast.nodes[g].line;
            let at = crate::diag::Line {
                col: l.col + "atomic ".len(),
                ..l
            };
            let msg = format!(
                "an atomic holds an integer scalar or bool, and {} is a {ts}",
                names[0]
            );
            return report(ast, at, msg);
        }
    }
    // Idents that are the receiver of a method call.
    let mut receivers = HashSet::new();
    for n in &ast.nodes {
        if let NodeKind::Call { callee, .. } = &n.kind {
            // A call's callee names a function, never a variable.
            receivers.insert(*callee);
            if let NodeKind::Dot { obj, .. } = &ast.nodes[*callee].kind {
                receivers.insert(*obj);
            }
        }
    }
    // A local or parameter of the same name hides the atomic.
    let mut locals = HashSet::new();
    for n in &ast.nodes {
        if let NodeKind::VarDecl {
            is_global: false,
            names,
            ..
        } = &n.kind
        {
            locals.extend(names.iter().cloned());
        }
    }
    for f in &ast.functions {
        locals.extend(f.params.iter().map(|p| p.name.clone()));
    }
    for n in 0..ast.nodes.len() {
        if let NodeKind::Ident { name, ns } = &ast.nodes[n].kind
            && !receivers.contains(&n)
            && !(ns.is_empty() && locals.contains(name))
            && !ast.stdlib_file(ast.nodes[n].line.file_idx)
            && (ast
                .surface
                .atomics
                .contains(&super::Ast::qualified_name(ns, name))
                || ast.surface.atomics.contains(name))
        {
            let msg = format!("the atomic {name} is used only through its methods");
            let l = ast.nodes[n].line;
            return report(ast, l, msg);
        }
    }
    false
}
