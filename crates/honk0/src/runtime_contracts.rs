use std::collections::HashSet;

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::diag::Line;
use crate::token::TType;

fn ident(ast: &mut Ast, name: String, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::Ident {
            name,
            ns: String::new(),
        },
        line,
    )
}

fn block(ast: &mut Ast, stmts: Vec<NodeId>, tail: Option<NodeId>, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::Block {
            stmts,
            tail,
            broken_at: -1,
        },
        line,
    )
}

fn binding(ast: &mut Ast, name: String, init: NodeId, line: Line) -> NodeId {
    ast.new_node(
        NodeKind::VarDecl {
            is_var: false,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![name],
            ns: String::new(),
            ty: None,
            inits: vec![init],
            doc: String::new(),
        },
        line,
    )
}

pub(crate) fn decidable(
    ast: &Ast,
    id: NodeId,
    ns: &str,
    ghosts: &HashSet<(String, String)>,
    fields: &HashSet<String>,
) -> bool {
    match &ast.nodes[id].kind {
        NodeKind::Ident { name, .. } if name == "forall" || name == "exists" => return false,
        NodeKind::Dot { name, .. } if fields.contains(name) => return false,
        NodeKind::Call { callee, .. } => {
            if let NodeKind::Ident { name, ns: qns } = &ast.nodes[*callee].kind {
                let qns = if qns.is_empty() { ns } else { qns };
                if ghosts.contains(&(qns.to_owned(), name.clone())) {
                    return false;
                }
            }
        }
        _ => {}
    }
    let mut ok = true;
    children(ast, id, |c| ok &= decidable(ast, c, ns, ghosts, fields));
    ok
}

pub(crate) fn unwrap_refined(ast: &Ast, mut t: TypeId) -> (TypeId, bool) {
    let mut has_ix = ast.types[t].ix.is_some();
    while let TypeKind::Refined { base, .. } = ast.types[t].kind {
        t = base;
        has_ix |= ast.types[t].ix.is_some();
    }
    (t, has_ix)
}

pub(crate) fn is_i64_type(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| {
        let (u, has_ix) = unwrap_refined(ast, t);
        !has_ix && matches!(ast.types[u].kind, TypeKind::PrimInt(IntStorage::I64))
    })
}

pub(crate) fn is_arr_type(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| {
        let (t, _) = unwrap_refined(ast, t);
        let u = ast.types[t].ref_sub().unwrap_or(t);
        let (u, _) = unwrap_refined(ast, u);
        matches!(
            ast.types[u].kind,
            TypeKind::Array { .. } | TypeKind::Slice { .. }
        )
    })
}

pub(crate) fn param_scope(ast: &Ast, sf: &SFunction) -> (HashSet<String>, HashSet<String>) {
    let (mut iv, mut av) = (HashSet::new(), HashSet::new());
    for p in &sf.params {
        if is_i64_type(ast, p.ty) {
            iv.insert(p.name.clone());
        } else if is_arr_type(ast, p.ty) {
            av.insert(p.name.clone());
        }
    }
    (iv, av)
}

pub(crate) fn assumable_term(
    ast: &Ast,
    id: NodeId,
    int_vars: &HashSet<String>,
    arr_vars: &HashSet<String>,
) -> bool {
    match &ast.nodes[id].kind {
        NodeKind::IntLit { val, is_uns, .. } => !*is_uns && (0..=0x3fff_ffff).contains(val),
        NodeKind::Ident { name, ns } => ns.is_empty() && int_vars.contains(name),
        NodeKind::Dot { obj, name, ns, .. } => {
            ns.is_empty()
                && name == "len"
                && matches!(&ast.nodes[*obj].kind, NodeKind::Ident { name, ns } if ns.is_empty() && arr_vars.contains(name))
        }
        NodeKind::Binary {
            op: TType::Plus | TType::Minus,
            lhs,
            rhs,
        } => {
            assumable_term(ast, *lhs, int_vars, arr_vars)
                && assumable_term(ast, *rhs, int_vars, arr_vars)
        }
        _ => false,
    }
}

pub(crate) fn assumable_cond(
    ast: &Ast,
    id: NodeId,
    int_vars: &HashSet<String>,
    arr_vars: &HashSet<String>,
) -> bool {
    match &ast.nodes[id].kind {
        NodeKind::Unary {
            op: TType::Not,
            expr,
        } => assumable_cond(ast, *expr, int_vars, arr_vars),
        NodeKind::Binary {
            op: TType::AndAnd | TType::OrOr,
            lhs,
            rhs,
        } => {
            assumable_cond(ast, *lhs, int_vars, arr_vars)
                && assumable_cond(ast, *rhs, int_vars, arr_vars)
        }
        NodeKind::Binary {
            op: TType::Lt | TType::LtEq | TType::Gt | TType::GtEq | TType::Eq | TType::Neq,
            lhs,
            rhs,
        } => {
            assumable_term(ast, *lhs, int_vars, arr_vars)
                && assumable_term(ast, *rhs, int_vars, arr_vars)
        }
        _ => false,
    }
}

struct Lowering {
    fid: FnId,
    name: String,
    ns: String,
    ensures: Vec<Contract>,
    entry: Vec<NodeId>,
    serial: usize,
    rets: Vec<TypeId>,
    value_return: bool,
}

impl Lowering {
    fn fresh(&mut self, what: &str) -> String {
        let name = format!("#honk_contract_{what}_{}_{}", self.fid, self.serial);
        self.serial += 1;
        name
    }

    fn prepare(&mut self, ast: &mut Ast, id: NodeId) {
        let line = ast.nodes[id].line;
        if let NodeKind::Call { callee, args, .. } = ast.nodes[id].kind.clone()
            && let NodeKind::Ident { name, .. } = &ast.nodes[callee].kind
            && name == "old"
            && args.len() == 1
        {
            let name = self.fresh("old");
            let value = clone_tree(ast, args[0]);
            self.entry.push(binding(ast, name.clone(), value, line));
            ast.nodes[id].kind = NodeKind::Ident {
                name,
                ns: String::new(),
            };
            return;
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.prepare(ast, c);
        }
    }

    fn result(ast: &mut Ast, id: NodeId, name: &str) {
        if let NodeKind::Ident { name: n, ns } = &mut ast.nodes[id].kind
            && n == "result"
        {
            *n = name.to_owned();
            ns.clear();
            return;
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            Self::result(ast, c, name);
        }
    }

    fn check(ast: &mut Ast, c: &Contract, result: Option<&str>) -> NodeId {
        let condition = clone_tree(ast, c.expr);
        if let Some(name) = result {
            Self::result(ast, condition, name);
        }
        let condition = ast.new_node(
            NodeKind::Unary {
                op: TType::Not,
                expr: condition,
            },
            c.line,
        );
        let callee = ast.new_node(
            NodeKind::Ident {
                name: "\u{1f}contract".to_owned(),
                ns: String::new(),
            },
            c.line,
        );
        let message = ast.new_node(
            NodeKind::StrLit {
                val: match c.kind {
                    ContractKind::Requires => b"requires contract failed".to_vec(),
                    _ => b"ensures contract failed".to_vec(),
                },
                multiline: false,
            },
            c.line,
        );
        let call = ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args: vec![message],
                trailing: None,
            },
            c.line,
        );
        let then_b = block(ast, vec![call], None, c.line);
        ast.new_node(
            NodeKind::IfExpr {
                cond: condition,
                then_b,
                else_b: None,
            },
            c.line,
        )
    }

    fn exit(&mut self, ast: &mut Ast, vals: Vec<NodeId>, line: Line) -> (Vec<NodeId>, Vec<NodeId>) {
        let mut stmts = Vec::new();
        let mut results = Vec::new();
        let mut names = Vec::new();
        if vals.len() == 1 && self.rets.len() > 1 {
            for _ in &self.rets.clone() {
                let name = self.fresh("result");
                results.push(ident(ast, name.clone(), line));
                names.push(name);
            }
            let decl = binding(ast, names[0].clone(), vals[0], line);
            if let NodeKind::VarDecl { names: bound, .. } = &mut ast.nodes[decl].kind {
                *bound = names.clone();
            }
            stmts.push(decl);
        } else {
            for (i, value) in vals.into_iter().enumerate() {
                let name = self.fresh("result");
                let decl = binding(ast, name.clone(), value, line);
                if let NodeKind::VarDecl { ty, .. } = &mut ast.nodes[decl].kind {
                    *ty = self.rets.get(i).copied();
                }
                stmts.push(decl);
                results.push(ident(ast, name.clone(), line));
                names.push(name);
            }
        }
        for c in &self.ensures {
            stmts.push(Self::check(ast, c, names.first().map(String::as_str)));
        }
        (stmts, results)
    }

    fn returns(&mut self, ast: &mut Ast, id: NodeId, local: bool) {
        match ast.nodes[id].kind.clone() {
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
            NodeKind::WithExpr {
                inline_members,
                body,
                ..
            } => {
                for m in inline_members {
                    self.returns(ast, m.body, false);
                }
                self.returns(ast, body, local);
                return;
            }
            NodeKind::Return { vals, from, ns } => {
                if !(if from.is_empty() {
                    local
                } else {
                    from == self.name && (ns.is_empty() || ns == self.ns)
                }) {
                    return;
                }
                self.value_return |= !vals.is_empty();
                let line = ast.nodes[id].line;
                let (mut stmts, vals) = self.exit(ast, vals, line);
                stmts.push(ast.new_node(NodeKind::Return { vals, from, ns }, line));
                let replacement = block(ast, stmts, None, line);
                ast.nodes[id].kind = ast.nodes[replacement].kind.clone();
                return;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.returns(ast, c, local);
        }
    }
}

// Keep ghost clauses for the proof pass; executable clauses get normal typed
// control flow so contract failures use the same Check dispatch as source calls.
pub(crate) fn ghost_functions(ast: &Ast) -> HashSet<(String, String)> {
    ast.functions
        .iter()
        .filter(|f| f.is_spec || f.is_proof || f.is_property || f.is_by_only)
        .map(|f| (f.ns.clone(), f.name.clone()))
        .collect()
}

pub fn lower(ast: &mut Ast, fields: &HashSet<String>) {
    let ghosts = ghost_functions(ast);
    for fid in 0..ast.functions.len() {
        let sf = ast.functions[fid].clone();
        let Some(body) = sf.body else {
            continue;
        };
        if sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only {
            continue;
        }
        let (int_vars, arr_vars) = param_scope(ast, &sf);
        let assumes: Vec<_> = sf
            .contracts
            .iter()
            .filter(|c| {
                c.kind == ContractKind::Requires
                    && assumable_cond(ast, c.expr, &int_vars, &arr_vars)
            })
            .cloned()
            .collect();
        let clauses: Vec<_> = if sf.verified_props.is_empty() {
            sf.contracts
                .iter()
                .filter(|c| {
                    // A `requires` is checked at run time only where a call
                    // discharges it with `runtime_check()` (proofs §4.1).
                    c.kind == ContractKind::Ensures
                        && decidable(ast, c.expr, &sf.ns, &ghosts, fields)
                })
                .cloned()
                .collect()
        } else {
            vec![]
        };
        if assumes.is_empty() && clauses.is_empty() {
            continue;
        }
        let mut lowering = Lowering {
            fid,
            name: sf.name,
            ns: sf.ns,
            ensures: vec![],
            entry: vec![],
            serial: 0,
            rets: sf.rets.clone(),
            value_return: false,
        };
        for c in &assumes {
            let cond = clone_tree(ast, c.expr);
            let callee = ident(ast, "\u{1f}assume".to_owned(), c.line);
            lowering.entry.push(ast.new_node(
                NodeKind::Call {
                    callee,
                    tyargs: vec![],
                    args: vec![cond],
                    trailing: None,
                },
                c.line,
            ));
        }
        for c in &clauses {
            let mut c = c.clone();
            c.expr = clone_tree(ast, c.expr);
            lowering.prepare(ast, c.expr);
            lowering.ensures.push(c);
        }
        let runtime = clone_tree(ast, body);
        if !lowering.ensures.is_empty() {
            lowering.returns(ast, runtime, true);
        }
        let (mut stmts, tail) = match ast.nodes[runtime].kind.clone() {
            NodeKind::Block { stmts, tail, .. } => (stmts, tail),
            _ => (vec![], Some(runtime)),
        };
        let tail = if !lowering.ensures.is_empty()
            && (tail.is_some() || (sf.rets.is_empty() && !lowering.value_return))
        {
            let (checks, values) = lowering.exit(ast, tail.into_iter().collect(), sf.line);
            stmts.extend(checks);
            if values.len() > 1 {
                stmts.push(ast.new_node(
                    NodeKind::Return {
                        vals: values,
                        from: String::new(),
                        ns: String::new(),
                    },
                    sf.line,
                ));
                None
            } else {
                values.first().copied()
            }
        } else {
            tail
        };
        lowering.entry.extend(stmts);
        ast.functions[fid].body = Some(block(ast, lowering.entry, tail, sf.line));
    }
}
