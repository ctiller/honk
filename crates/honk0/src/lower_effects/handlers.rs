//! Handler operations as functions (effects §3.2 cases 1 and 2).

use crate::ast::*;
use crate::clone::clone_tree;
use crate::diag::Line;

pub fn new_function(
    name: String,
    params: Vec<Param>,
    rets: Vec<TypeId>,
    body: Option<NodeId>,
    is_nested: bool,
    line: Line,
) -> SFunction {
    let has_rets = !rets.is_empty();
    SFunction {
        name: name.clone(),
        ns: String::new(),
        qname: name,
        cname: String::new(),
        dylib: String::new(),
        is_pub: false,
        is_nested,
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
        verified_props: Vec::new(),
        outer: None,
        generics: Vec::new(),
        params,
        has_rets,
        rets,
        has_effect_row: false,
        effects: Vec::new(),
        contracts: Vec::new(),
        body,
        by_block: None,
        broken: false,
        broken_sig: false,
        handled_original: None,
        specs: Vec::new(),
        line,
        name_at: line,
        end: line,
        doc: String::new(),
    }
}

/// Whether type `t` mentions one of the generic parameters `names`.
pub(super) fn mentions(ast: &Ast, t: TypeId, names: &[GenericParam]) -> bool {
    match &ast.types[t].kind {
        TypeKind::Generic { name, args, .. } | TypeKind::Unresolved { name, args, .. } => {
            names.iter().any(|g| &g.name == name) || args.iter().any(|&a| mentions(ast, a, names))
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            mentions(ast, *sub, names)
        }
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| mentions(ast, a, names))
        }
        _ => false,
    }
}

/// An effect declaration's type `t` for the effect's arguments `args`: a
/// generic parameter becomes its argument; None where that is not known.
fn subst(ast: &Ast, eff: EffectId, args: &[TypeId], t: TypeId) -> Option<TypeId> {
    let generics = &ast.effects[eff].generics;
    if let TypeKind::Generic { name, .. } | TypeKind::Unresolved { name, .. } = &ast.types[t].kind
        && let Some(i) = generics.iter().position(|g| &g.name == name)
    {
        return args.get(i).copied();
    }
    (!mentions(ast, t, generics)).then_some(t)
}

/// A function `name` for handler operation `m` of effect `eff` (with
/// arguments `args`): its parameters are the operation's, without the
/// continuation, and a body that resumes in tail position returns instead.
pub fn op_function(
    ast: &mut Ast,
    eff: Option<EffectId>,
    args: &[TypeId],
    m: &HandlerMember,
    name: String,
    top: bool,
    region: &str,
) -> FnId {
    let decl = eff.and_then(|e| {
        ast.effects[e]
            .members
            .iter()
            .find(|d| d.name == m.name)
            .cloned()
    });
    let mut params: Vec<Param> = m.params.iter().filter(|p| !p.is_tracked).cloned().collect();
    let mut rets = Vec::new();
    if let (Some(e), Some(d)) = (eff, &decl) {
        for (i, p) in params.iter_mut().enumerate() {
            if p.ty.is_none() {
                p.ty = d
                    .params
                    .get(i)
                    .and_then(|dp| dp.ty)
                    .and_then(|t| subst(ast, e, args, t))
                    .filter(|&t| !mentions(ast, t, &d.generics));
            }
        }
        // A result naming the member's own generics (`-> T`, effects §3.3)
        // is the call site's to choose: honk0 leaves it to inference.
        let r: Vec<Option<TypeId>> = d
            .rets
            .iter()
            .map(|&t| subst(ast, e, args, t).filter(|&t| !mentions(ast, t, &d.generics)))
            .collect();
        if r.iter().all(|t| t.is_some()) {
            rets = r.into_iter().flatten().collect();
        }
    }
    let body = clone_tree(ast, m.body);
    super::exits::rewrite_exits(ast, body, region);
    // A call of it resumes unless the member's `ensures` is `false` (§7.3).
    if decl.as_ref().is_some_and(|d| !d.never_resumes) {
        ast.surface.resuming_ops.insert(name.clone());
    }
    let mut sf = new_function(name, params, rets, Some(body), !top, m.line);
    // A body for a member declared checkfree must be (proofs §4.1).
    sf.checkfree = decl.as_ref().is_some_and(|d| d.checkfree);
    // A member generic over a function value takes it as the operation's
    // generic (its other generics are left to inference, as above).
    if let Some(d) = &decl {
        sf.generics = d
            .generics
            .iter()
            .filter(|g| {
                g.bound
                    .is_some_and(|b| matches!(ast.types[b].kind, TypeKind::Fn { .. }))
            })
            .cloned()
            .collect();
    }
    let fid = ast.functions.len();
    ast.functions.push(sf);
    fid
}

/// The region of a `with` whose handler unwinds, as a nested function
/// `name` (effects §3.2 case 2): its declaration, and a call of it.
pub fn region_function(
    ast: &mut Ast,
    name: &str,
    body: NodeId,
    owner: Option<FnId>,
    line: crate::diag::Line,
) -> (NodeId, NodeId) {
    let mut sf = new_function(
        name.to_string(),
        Vec::new(),
        Vec::new(),
        Some(body),
        true,
        line,
    );
    sf.outer = owner;
    let f = ast.functions.len();
    ast.functions.push(sf);
    let decl = ast.new_node(NodeKind::FnDecl(f), line);
    let callee = ast.new_node(
        NodeKind::Ident {
            name: name.to_string(),
            ns: String::new(),
        },
        line,
    );
    let call = ast.new_node(
        NodeKind::Call {
            callee,
            tyargs: Vec::new(),
            args: Vec::new(),
            trailing: None,
        },
        line,
    );
    (decl, call)
}
