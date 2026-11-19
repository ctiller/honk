//! Spec code where it runs (proofs §4.6): a `runtime_check()` discharge's
//! claim, a checked contract, and the spec functions they call compute
//! integers and reals exactly. After the contracts are lowered to checks,
//! each check's condition is rewritten so that every value of spec type
//! `int`, `nat` or `real` is a handle (a `u64`) the runtime's exact
//! arithmetic (runtime/exact.rs) works on; a machine value stays one where
//! its machine meaning is the exact one. A condition this cannot type (a
//! name or call whose type is unknown here) is left as it was, with its
//! machine meaning.

use std::collections::HashMap;

use crate::ast::*;
use crate::clone::children;
use crate::diag::Line;
use crate::spec_types::{SpecTy, spec_type};
use crate::token::TType;

#[derive(Debug, Clone, Copy, PartialEq)]
enum St {
    Bool,
    M(IntStorage),
    F(bool),
    Int,
    Nat,
    Real,
    /// An unconstrained integer constant.
    CInt,
    /// An unconstrained float constant.
    CFlt,
    /// Any other machine value, of this type.
    Agg(TypeId),
    Unknown,
}

impl St {
    fn exact(self) -> bool {
        matches!(self, St::Int | St::Nat | St::Real)
    }
    fn integer(self) -> bool {
        matches!(self, St::Int | St::Nat | St::M(_) | St::CInt)
    }
}

#[derive(Debug, Clone)]
struct V {
    node: NodeId,
    st: St,
    /// A CInt's value.
    k: i128,
}

type Fail<T> = Result<T, ()>;

/// The exact operations, as the runtime declares them: Honk name, C name,
/// parameters, result. `s` is the u8 slice, `h` a handle.
const OPS: &[(&str, &str, &str, char)] = &[
    ("x_i64", "gs_x_i64", "i", 'h'),
    ("x_u64", "gs_x_u64", "u", 'h'),
    ("x_add", "gs_x_add", "hh", 'h'),
    ("x_sub", "gs_x_sub", "hh", 'h'),
    ("x_mul", "gs_x_mul", "hh", 'h'),
    ("x_div", "gs_x_div", "hh", 'h'),
    ("x_mod", "gs_x_mod", "hh", 'h'),
    ("x_neg", "gs_x_neg", "h", 'h'),
    ("x_cmp", "gs_x_cmp", "hh", 'i'),
    ("x_and", "gs_x_and", "hh", 'h'),
    ("x_or", "gs_x_or", "hh", 'h'),
    ("x_xor", "gs_x_xor", "hh", 'h'),
    ("x_not", "gs_x_not", "h", 'h'),
    ("x_shl", "gs_x_shl", "hh", 'h'),
    ("x_shr", "gs_x_shr", "hh", 'h'),
    ("x_bits", "gs_x_bits", "h", 'u'),
    ("x_to", "gs_x_to", "hi", 'u'),
    ("x_nat", "gs_x_nat", "h", 'h'),
    ("x_r_int", "gs_x_r_int", "h", 'h'),
    ("x_r_f64", "gs_x_r_f64", "d", 'h'),
    ("x_radd", "gs_x_radd", "hh", 'h'),
    ("x_rsub", "gs_x_rsub", "hh", 'h'),
    ("x_rmul", "gs_x_rmul", "hh", 'h'),
    ("x_rdiv", "gs_x_rdiv", "hh", 'h'),
    ("x_rneg", "gs_x_rneg", "h", 'h'),
    ("x_rcmp", "gs_x_rcmp", "hh", 'i'),
    ("x_f64", "gs_x_f64", "h", 'd'),
    ("x_f32", "gs_x_f32", "h", 'f'),
    ("x_lit", "gs_x_lit", "si", 'h'),
];

fn storage_code(s: IntStorage) -> i64 {
    match s {
        IntStorage::I8 => 0,
        IntStorage::I16 => 1,
        IntStorage::I32 => 2,
        IntStorage::I64 | IntStorage::Varint => 3,
        IntStorage::U8 => 4,
        IntStorage::U16 => 5,
        IntStorage::U32 => 6,
        IntStorage::U64 => 7,
    }
}

fn storage_range(s: IntStorage) -> (i128, i128) {
    match s {
        IntStorage::I8 => (-128, 127),
        IntStorage::I16 => (-32768, 32767),
        IntStorage::I32 => (i32::MIN as i128, i32::MAX as i128),
        IntStorage::I64 | IntStorage::Varint => (i64::MIN as i128, i64::MAX as i128),
        IntStorage::U8 => (0, 255),
        IntStorage::U16 => (0, 65535),
        IntStorage::U32 => (0, u32::MAX as i128),
        IntStorage::U64 => (0, u64::MAX as i128),
    }
}

/// Whether every value of `from` is one of `to`.
fn widens(from: IntStorage, to: IntStorage) -> bool {
    let (a, b) = storage_range(from);
    let (c, d) = storage_range(to);
    c <= a && b <= d
}

#[derive(Default)]
struct Env {
    vars: Vec<(String, St)>,
}

impl Env {
    fn get(&self, name: &str) -> St {
        (self.vars.iter().rev())
            .find(|(n, _)| n == name)
            .map_or(St::Unknown, |(_, s)| *s)
    }
}

struct Exact {
    ops: HashMap<&'static str, FnId>,
    twins: HashMap<FnId, FnId>,
    /// The function whose body is lowered: its namespace, and its result's
    /// spec type where it is a spec function's twin.
    ns: String,
    ret: Option<St>,
    /// The condition lowered last uses exact arithmetic.
    used: bool,
}

pub fn lower(ast: &mut Ast) {
    let mut ex = Exact {
        ops: HashMap::new(),
        twins: HashMap::new(),
        ns: String::new(),
        ret: None,
        used: false,
    };
    let n = ast.functions.len();
    for f in 0..n {
        let sf = &ast.functions[f];
        if sf.is_spec
            || sf.is_proof
            || sf.is_property
            || sf.is_demand
            || sf.is_by_only
            || sf.is_extern
            || sf.broken
        {
            continue;
        }
        let Some(body) = sf.body else { continue };
        let mut env = Env::default();
        for p in &sf.params {
            let st = p.ty.map_or(St::Unknown, |t| st_of(ast, t));
            env.vars.push((p.name.clone(), st));
        }
        ex.ns = sf.ns.clone();
        ex.ret = None;
        ex.walk(ast, body, &mut env);
    }
}

mod expr;
mod ops;
mod types;

use types::*;

impl Exact {
    fn op(&mut self, ast: &mut Ast, name: &'static str) -> String {
        let full = format!("\u{1f}{name}");
        if self.ops.contains_key(name) {
            return full;
        }
        let &(_, cname, params, ret) = OPS.iter().find(|o| o.0 == name).unwrap();
        let line = Line::default();
        let ty = |ast: &mut Ast, c: char| -> TypeId {
            match c {
                'h' | 'u' => ast.int_types[IntStorage::U64 as usize],
                'i' => ast.int_types[IntStorage::I64 as usize],
                'd' => ast.flt_types[1],
                'f' => ast.flt_types[0],
                _ => {
                    let u8t = ast.int_types[IntStorage::U8 as usize];
                    let s = ast.slice_of(u8t, line);
                    ast.types[s].cq = true;
                    s
                }
            }
        };
        let params: Vec<Param> = (params.chars().enumerate())
            .map(|(i, c)| Param {
                name: format!("a{i}"),
                ty: Some(ty(ast, c)),
                default_val: None,
                is_var: false,
                is_tracked: false,
                line,
            })
            .collect();
        let rets = vec![ty(ast, ret)];
        let fid = ast.functions.len();
        ast.functions.push(SFunction {
            name: full.clone(),
            ns: String::new(),
            qname: full.clone(),
            cname: cname.to_owned(),
            dylib: String::new(),
            is_pub: false,
            is_nested: false,
            is_extern: true,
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
            params,
            has_rets: true,
            rets,
            has_effect_row: true,
            effects: vec![],
            contracts: vec![],
            body: None,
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
        ast.namespaces
            .entry(String::new())
            .or_default()
            .function_map
            .entry(full.clone())
            .or_default()
            .push(fid);
        self.ops.insert(name, fid);
        full
    }

    fn call(&mut self, ast: &mut Ast, name: &'static str, args: Vec<NodeId>, line: Line) -> NodeId {
        self.used = true;
        let full = self.op(ast, name);
        let callee = new(
            ast,
            NodeKind::Ident {
                name: full,
                ns: String::new(),
            },
            line,
        );
        new(
            ast,
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args,
                trailing: None,
            },
            line,
        )
    }

    /// The executable code of a function body, finding each check.
    fn walk(&mut self, ast: &mut Ast, id: NodeId, env: &mut Env) {
        match ast.nodes[id].kind.clone() {
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
            NodeKind::Block { stmts, tail, .. } => {
                let mark = env.vars.len();
                for s in stmts {
                    self.walk(ast, s, env);
                }
                if let Some(t) = tail {
                    self.walk(ast, t, env);
                }
                env.vars.truncate(mark);
                return;
            }
            NodeKind::VarDecl {
                names, ty, inits, ..
            } => {
                for &i in &inits {
                    self.walk(ast, i, env);
                }
                // An `ensures`' `old(e)`, bound at entry: spec code, so exact.
                if ty.is_none()
                    && names.len() == 1
                    && inits.len() == 1
                    && names[0].starts_with("#honk_contract_old_")
                    && let Some((n, st)) = self.spec_value(ast, inits[0], env)
                {
                    if let NodeKind::VarDecl { inits, .. } = &mut ast.nodes[id].kind {
                        inits[0] = n;
                    }
                    env.vars.push((names[0].clone(), st));
                    return;
                }
                let st = match ty {
                    Some(t) => st_of(ast, t),
                    None if names.len() == 1 && inits.len() == 1 => infer(ast, inits[0], env),
                    None => St::Unknown,
                };
                for n in names {
                    env.vars.push((n, st));
                }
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
                self.walk(ast, iter, env);
                let mark = env.vars.len();
                if !var.is_empty() {
                    let st = match (var_type, &ast.nodes[iter].kind) {
                        (Some(t), _) => st_of(ast, t),
                        (None, NodeKind::RangeExpr { lo, .. }) => match infer(ast, *lo, env) {
                            St::CInt => St::M(IntStorage::I64),
                            s => s,
                        },
                        _ => St::Unknown,
                    };
                    env.vars.push((var, st));
                }
                if !idx_var.is_empty() {
                    let st = idx_type.map_or(St::M(IntStorage::I64), |t| st_of(ast, t));
                    env.vars.push((idx_var, st));
                }
                self.walk(ast, body, env);
                env.vars.truncate(mark);
                return;
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                // An arm's pattern may bind names this does not type.
                self.walk(ast, scrutinee, env);
                for a in arms {
                    let mark = env.vars.len();
                    if let Some(p) = &a.pat
                        && !p.binder.is_empty()
                    {
                        env.vars.push((p.binder.clone(), St::Unknown));
                    }
                    if let Some(b) = a.body {
                        self.walk(ast, b, env);
                    }
                    env.vars.truncate(mark);
                }
                return;
            }
            NodeKind::Call { callee, args, .. }
                if args.len() == 1
                    && matches!(&ast.nodes[callee].kind, NodeKind::Ident { name, .. } if name == "\u{1f}assert") =>
            {
                if let Some(n) = self.root(ast, args[0], env)
                    && let NodeKind::Call { args, .. } = &mut ast.nodes[id].kind
                {
                    args[0] = n;
                }
                return;
            }
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b: None,
            } if is_contract_block(ast, then_b) => {
                if let NodeKind::Unary {
                    op: TType::Not,
                    expr,
                } = ast.nodes[cond].kind
                    && let Some(n) = self.root(ast, expr, env)
                    && let NodeKind::Unary { expr, .. } = &mut ast.nodes[cond].kind
                {
                    *expr = n;
                }
                return;
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, id, |c| kids.push(c));
        for c in kids {
            self.walk(ast, c, env);
        }
    }

    /// A check's condition, exactly; None leaves it as it was.
    fn root(&mut self, ast: &mut Ast, id: NodeId, env: &Env) -> Option<NodeId> {
        let mut env2 = Env {
            vars: env.vars.clone(),
        };
        self.used = false;
        let v = self.ex(ast, id, &mut env2).ok()?;
        (v.st == St::Bool && self.used).then_some(v.node)
    }

    /// A spec value bound by executable code: exactly, where that differs.
    fn spec_value(&mut self, ast: &mut Ast, id: NodeId, env: &Env) -> Option<(NodeId, St)> {
        let mut env2 = Env {
            vars: env.vars.clone(),
        };
        self.used = false;
        let v = self.ex(ast, id, &mut env2).ok()?;
        let v = if v.st == St::CInt {
            V {
                node: self.int_of(ast, &v).ok()?,
                st: St::Int,
                k: 0,
            }
        } else {
            v
        };
        (self.used && v.st.exact()).then_some((v.node, v.st))
    }
}
