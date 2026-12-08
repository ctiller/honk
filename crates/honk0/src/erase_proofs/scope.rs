//! Evidence scope checks made before proofs are erased (proofs §4.8), and
//! `discharge p;` (§4.1), which parses as the call `p.#discharge()`
//! (parser/evidence.rs): moved into it, `p` is dropped in its body, so
//! discharged there. Each tracked struct and enum gets its own method,
//! requiring a struct's `discharge requires` predicate of the value, so
//! that the call's evidence covers the discharge as it covers any
//! `requires`, and `runtime_check()` checks it in the call's twin
//! (runtime_checks.rs). A generic one takes what is not tracked, which the
//! evidence judge rejects (typecheck/evidence_judge.rs).

use crate::ast::*;
use crate::clone::clone_tree;
use crate::diag::Line;

pub const DISCHARGE: &str = "#discharge";

/// Whether `e` is the call `discharge p;` stands for.
pub fn is_discharge_call(ast: &Ast, e: NodeId) -> bool {
    let NodeKind::Call { callee, .. } = ast.nodes[e].kind else {
        return false;
    };
    matches!(&ast.nodes[callee].kind, NodeKind::Dot { name, .. } if name.starts_with(DISCHARGE))
}

fn has_ensures(f: &SFunction) -> bool {
    f.contracts.iter().any(|c| c.kind == ContractKind::Ensures)
}

/// Function evidence covers only the function's declared or inherited
/// `ensures` (proofs §4.8): with none, it covers nothing, an error. A
/// proof's or property's evidence proves its claim, and an out-of-line
/// `by` binds a demand (§4.4).
pub(super) fn check_function_evidence(ast: &mut Ast) {
    for f in 0..ast.functions.len() {
        let sf = &ast.functions[f];
        let Some(by) = sf.by_block else { continue };
        if sf.is_proof || sf.is_property || sf.is_by_only || has_ensures(sf) {
            continue;
        }
        let inherited = ast.functions.iter().enumerate().any(|(d, df)| {
            d != f && df.is_demand && df.ns == sf.ns && df.name == sf.name && has_ensures(df)
        });
        if !inherited {
            let at = ast.nodes[by].line;
            let msg = "function evidence covers only the function's ensures, and it has none \
                       (proofs §4.8)";
            ast.surface.deferred.push((at, msg.to_owned()));
        }
    }
}

/// Adds the discharge methods when the program has a `discharge`.
pub(super) fn add_discharge_methods(ast: &mut Ast) {
    let used = ast
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, NodeKind::Dot { name, .. } if name == DISCHARGE));
    if !used {
        return;
    }
    for s in 0..ast.structs.len() {
        let st = &ast.structs[s];
        if st.is_tracked && st.generics.is_empty() && !st.unknown {
            let (ns, pred, line) = (st.ns.clone(), st.discharge_req, st.line);
            let ty = ast.struct_of(s, Vec::new(), line);
            discharge_method(ast, &ns, Some(ty), pred, line);
        }
    }
    for e in 0..ast.enums.len() {
        let en = &ast.enums[e];
        if en.is_tracked && en.generics.is_empty() {
            let (ns, line) = (en.ns.clone(), en.line);
            let ty = ast.enum_of(e, Vec::new(), false, line);
            discharge_method(ast, &ns, Some(ty), None, line);
        }
    }
    // (what is not tracked)
    let line = ast.functions.first().map(|f| f.line).unwrap_or_default();
    discharge_method(ast, "", None, None, line);
}

/// `fn #discharge(it: ty) requires pred; {}` in namespace `ns` (no
/// `requires` for no `pred`), generic over its parameter for no `ty`.
fn discharge_method(ast: &mut Ast, ns: &str, ty: Option<TypeId>, pred: Option<NodeId>, line: Line) {
    let contracts = pred
        .map(|p| Contract {
            kind: ContractKind::Requires,
            expr: clone_tree(ast, p),
            line,
        })
        .into_iter()
        .collect();
    let body = ast.new_node(
        NodeKind::Block {
            stmts: Vec::new(),
            tail: None,
            broken_at: -1,
        },
        line,
    );
    let fid = ast.functions.len();
    ast.functions.push(SFunction {
        name: DISCHARGE.to_owned(),
        ns: ns.to_owned(),
        qname: Ast::qualified_name(ns, DISCHARGE),
        cname: String::new(),
        dylib: String::new(),
        is_pub: true,
        is_nested: false,
        is_extern: false,
        is_export: false,
        is_rec: false,
        nonrec_read: Default::default(),
        is_thread: false,
        is_spec: false,
        is_property: false,
        is_proof: false,
        is_demand: false,
        is_by_only: false,
        checkfree: false,
        reads_all_tops: false,
        takes_loc: false,
        verified_props: vec![],
        outer: None,
        generics: vec![],
        params: vec![Param {
            name: "it".to_owned(),
            ty,
            default_val: None,
            is_var: false,
            is_tracked: false,
            line,
        }],
        has_rets: false,
        rets: vec![],
        has_effect_row: false,
        effects: vec![],
        contracts,
        body: Some(body),
        by_block: None,
        broken: false,
        broken_sig: false,
        handled_original: None,
        specs: vec![],
        line,
        name_at: line,
        end: line,
        doc: String::new(),
    });
    let decl = ast.new_node(NodeKind::FnDecl(fid), line);
    ast.topdecls.push(decl);
    ast.ns_mut(ns)
        .function_map
        .entry(DISCHARGE.to_owned())
        .or_default()
        .push(fid);
}
