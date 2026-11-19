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

fn st_of(ast: &Ast, t: TypeId) -> St {
    let mut t = t;
    loop {
        match &ast.types[t].kind {
            TypeKind::Refined { base, .. } => t = *base,
            TypeKind::Ref { sub, .. } if is_scalar(ast, *sub) => t = *sub,
            _ => break,
        }
    }
    match spec_type(ast, t) {
        Some(SpecTy::Int) => return St::Int,
        Some(SpecTy::Nat) => return St::Nat,
        Some(SpecTy::Real) => return St::Real,
        None => {}
    }
    match ast.types[t].kind {
        TypeKind::PrimInt(s) => St::M(s),
        TypeKind::PrimFloat { is_f32 } => St::F(is_f32),
        TypeKind::PrimBool => St::Bool,
        TypeKind::Generic { .. } | TypeKind::Unresolved { .. } | TypeKind::Void => St::Unknown,
        _ => St::Agg(t),
    }
}

fn is_scalar(ast: &Ast, t: TypeId) -> bool {
    matches!(
        ast.types[t].kind,
        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool
    ) || spec_type(ast, t).is_some()
}

/// Whether type t names a spec type anywhere.
fn holds_spec(ast: &Ast, t: TypeId, depth: usize) -> bool {
    if depth > 50 {
        return false;
    }
    if spec_type(ast, t).is_some() {
        return true;
    }
    match &ast.types[t].kind {
        TypeKind::Array { sub, .. }
        | TypeKind::Slice { sub }
        | TypeKind::Ref { sub, .. }
        | TypeKind::Refined { base: sub, .. } => holds_spec(ast, *sub, depth + 1),
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| holds_spec(ast, a, depth + 1))
        }
        _ => false,
    }
}

/// Type t with each spec type a handle's u64; only arrays hold one.
fn map_type(ast: &mut Ast, t: TypeId) -> Fail<TypeId> {
    if spec_type(ast, t).is_some() {
        return Ok(ast.int_types[IntStorage::U64 as usize]);
    }
    if !holds_spec(ast, t, 0) {
        return Ok(t);
    }
    match ast.types[t].kind.clone() {
        TypeKind::Array {
            akind,
            sub,
            size_expr,
            len_storage,
            size,
        } => {
            let sub = map_type(ast, sub)?;
            let mut te = ast.types[t].clone();
            te.kind = TypeKind::Array {
                akind,
                sub,
                size_expr,
                len_storage,
                size,
            };
            te.detail_id = ast.alloc_detail_id();
            ast.types.push(te);
            Ok(ast.types.len() - 1)
        }
        TypeKind::Refined { base, .. } => map_type(ast, base),
        _ => Err(()),
    }
}

fn line_of(ast: &Ast, id: NodeId) -> Line {
    ast.nodes[id].line
}

fn new(ast: &mut Ast, kind: NodeKind, line: Line) -> NodeId {
    let id = ast.new_node(kind, line);
    ast.nodes[id].end = line;
    id
}

fn int_lit(ast: &mut Ast, v: i64, line: Line) -> NodeId {
    new(
        ast,
        NodeKind::IntLit {
            val: v,
            attr: String::new(),
            is_uns: false,
        },
        line,
    )
}

fn binary(ast: &mut Ast, op: TType, lhs: NodeId, rhs: NodeId, line: Line) -> NodeId {
    new(ast, NodeKind::Binary { op, lhs, rhs }, line)
}

fn cast(ast: &mut Ast, expr: NodeId, ty: TypeId, unchecked: bool, line: Line) -> NodeId {
    new(
        ast,
        NodeKind::AsCast {
            expr,
            ty,
            unchecked,
        },
        line,
    )
}

/// A CInt's value: a literal, maybe negated.
fn const_int(ast: &Ast, id: NodeId) -> Option<i128> {
    match &ast.nodes[id].kind {
        NodeKind::IntLit { val, is_uns, .. } => Some(if *is_uns {
            *val as u64 as i128
        } else {
            *val as i128
        }),
        NodeKind::Unary {
            op: TType::Minus,
            expr,
        } => const_int(ast, *expr).map(|v| -v),
        _ => None,
    }
}

fn is_cmp(op: TType) -> bool {
    matches!(
        op,
        TType::Eq | TType::Neq | TType::Lt | TType::Gt | TType::LtEq | TType::GtEq
    )
}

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
                node: self.to_int(ast, &v).ok()?,
                st: St::Int,
                k: 0,
            }
        } else {
            v
        };
        (self.used && v.st.exact()).then_some((v.node, v.st))
    }

    fn to_int(&mut self, ast: &mut Ast, v: &V) -> Fail<NodeId> {
        let line = line_of(ast, v.node);
        match v.st {
            St::Int | St::Nat => Ok(v.node),
            St::M(s) => Ok(if s.is_unsigned() {
                self.call(ast, "x_u64", vec![v.node], line)
            } else {
                self.call(ast, "x_i64", vec![v.node], line)
            }),
            St::CInt => Ok(self.const_handle(ast, v.k, line)),
            _ => Err(()),
        }
    }

    fn const_handle(&mut self, ast: &mut Ast, k: i128, line: Line) -> NodeId {
        let m = k.unsigned_abs();
        let h = if m <= i64::MAX as u128 {
            let lit = int_lit(ast, m as i64, line);
            self.call(ast, "x_i64", vec![lit], line)
        } else {
            let lit = new(
                ast,
                NodeKind::IntLit {
                    val: m as u64 as i64,
                    attr: String::new(),
                    is_uns: true,
                },
                line,
            );
            self.call(ast, "x_u64", vec![lit], line)
        };
        if k < 0 {
            self.call(ast, "x_neg", vec![h], line)
        } else {
            h
        }
    }

    fn to_real(&mut self, ast: &mut Ast, v: &V) -> Fail<NodeId> {
        let line = line_of(ast, v.node);
        match v.st {
            St::Real => Ok(v.node),
            St::Int | St::Nat | St::M(_) | St::CInt => {
                let h = self.to_int(ast, v)?;
                Ok(self.call(ast, "x_r_int", vec![h], line))
            }
            St::F(_) => Ok(self.call(ast, "x_r_f64", vec![v.node], line)),
            St::CFlt => {
                let text = flt_text(ast, v.node).ok_or(())?;
                let s = new(
                    ast,
                    NodeKind::StrLit {
                        val: text.into_bytes(),
                        multiline: false,
                    },
                    line,
                );
                let one = int_lit(ast, 1, line);
                Ok(self.call(ast, "x_lit", vec![s, one], line))
            }
            _ => Err(()),
        }
    }

    /// v as a machine value, where it is one.
    fn machine(&mut self, v: &V) -> Fail<NodeId> {
        if v.st.exact() {
            return Err(());
        }
        Ok(v.node)
    }

    /// v converted to `to` where spec code passes, binds, assigns or
    /// returns it (proofs §4.6), its obligation checked.
    fn coerce(&mut self, ast: &mut Ast, v: &V, to: St, to_ty: Option<TypeId>) -> Fail<NodeId> {
        let line = line_of(ast, v.node);
        match to {
            St::Int => self.to_int(ast, v),
            St::Nat => {
                if v.st == St::Nat || matches!(v.st, St::M(s) if s.is_unsigned()) {
                    return self.to_int(ast, v);
                }
                if v.st == St::CInt && v.k >= 0 {
                    return self.to_int(ast, v);
                }
                let h = self.to_int(ast, v)?;
                Ok(self.call(ast, "x_nat", vec![h], line))
            }
            St::Real => self.to_real(ast, v),
            St::M(s) => match v.st {
                St::Int | St::Nat => {
                    let code = int_lit(ast, storage_code(s), line);
                    let bits = self.call(ast, "x_to", vec![v.node, code], line);
                    let t = ast.int_types[s as usize];
                    Ok(cast(ast, bits, t, true, line))
                }
                St::M(f) if !widens(f, s) => {
                    let h = self.to_int(ast, v)?;
                    let code = int_lit(ast, storage_code(s), line);
                    let bits = self.call(ast, "x_to", vec![h, code], line);
                    let t = ast.int_types[s as usize];
                    Ok(cast(ast, bits, t, true, line))
                }
                _ => self.machine(v),
            },
            _ => {
                let _ = to_ty;
                self.machine(v)
            }
        }
    }

    /// Expression id, exactly.
    fn ex(&mut self, ast: &mut Ast, id: NodeId, env: &mut Env) -> Fail<V> {
        let line = line_of(ast, id);
        let v = |node, st| V { node, st, k: 0 };
        match ast.nodes[id].kind.clone() {
            NodeKind::IntLit { .. } => Ok(V {
                node: id,
                st: St::CInt,
                k: const_int(ast, id).ok_or(())?,
            }),
            NodeKind::FltLit { .. } => Ok(v(id, St::CFlt)),
            NodeKind::BoolLit(_) => Ok(v(id, St::Bool)),
            NodeKind::StrLit { .. } => Ok(v(id, St::Unknown)),
            NodeKind::Ident { name, ns } if ns.is_empty() => {
                let st = env.get(&name);
                if st == St::Unknown {
                    // A global or constant: its declared type, if any.
                    return Ok(v(id, global_st(ast, &name, &self.ns)));
                }
                Ok(v(id, st))
            }
            NodeKind::Ident { .. } => Ok(v(id, St::Unknown)),
            NodeKind::Unary { op, expr } => self.unary(ast, op, expr, line, env),
            NodeKind::Binary { op, lhs, rhs } => self.binary(ast, op, lhs, rhs, line, env),
            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => self.cast(ast, expr, ty, unchecked, line, env),
            NodeKind::Call {
                callee,
                tyargs,
                args,
                trailing: None,
            } if tyargs.is_empty() => self.call_expr(ast, id, callee, args, line, env),
            NodeKind::Dot {
                obj,
                name,
                ns,
                incomplete,
            } => {
                let o = self.ex(ast, obj, env)?;
                let node = self.machine(&o)?;
                let st = match o.st {
                    St::Agg(t) => field_st(ast, t, &name),
                    _ => St::Unknown,
                };
                let n = new(
                    ast,
                    NodeKind::Dot {
                        obj: node,
                        name,
                        ns,
                        incomplete,
                    },
                    line,
                );
                Ok(v(n, st))
            }
            NodeKind::Index { obj, idx } => {
                let o = self.ex(ast, obj, env)?;
                let onode = self.machine(&o)?;
                let i = self.ex(ast, idx, env)?;
                let inode = match i.st {
                    St::CInt | St::M(_) | St::Unknown => i.node,
                    _ => self.coerce(ast, &i, St::M(IntStorage::I64), None)?,
                };
                let st = match o.st {
                    St::Agg(t) => elem_st(ast, t),
                    _ => St::Unknown,
                };
                let n = new(
                    ast,
                    NodeKind::Index {
                        obj: onode,
                        idx: inode,
                    },
                    line,
                );
                Ok(v(n, st))
            }
            NodeKind::Block { stmts, tail, .. } => {
                let mark = env.vars.len();
                let r = self.block(ast, &stmts, tail, line, env);
                env.vars.truncate(mark);
                r
            }
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b: Some(else_b),
            } => {
                let c = self.ex(ast, cond, env)?;
                if c.st != St::Bool {
                    return Err(());
                }
                let a = self.ex(ast, then_b, env)?;
                let b = self.ex(ast, else_b, env)?;
                let (an, bn, st) = self.join(ast, &a, &b)?;
                let (an, bn) = (as_block(ast, an), as_block(ast, bn));
                let n = new(
                    ast,
                    NodeKind::IfExpr {
                        cond: c.node,
                        then_b: an,
                        else_b: Some(bn),
                    },
                    line,
                );
                Ok(v(n, st))
            }
            NodeKind::StructLit {
                ty,
                inits,
                default_all,
            } => {
                let mut out = Vec::new();
                for fi in inits {
                    let x = self.ex(ast, fi.val, env)?;
                    let fst = field_st(ast, ty, &fi.name);
                    let node = match fst {
                        St::M(_) => self.coerce(ast, &x, fst, None)?,
                        _ => self.machine(&x)?,
                    };
                    out.push(FieldInit { val: node, ..fi });
                }
                let n = new(
                    ast,
                    NodeKind::StructLit {
                        ty,
                        inits: out,
                        default_all,
                    },
                    line,
                );
                Ok(v(n, St::Agg(ty)))
            }
            NodeKind::ArrayLit { .. } if !needs_exact(ast, id, env) => Ok(v(id, St::Unknown)),
            _ if !needs_exact(ast, id, env) => Ok(v(id, infer(ast, id, env))),
            _ => Err(()),
        }
    }

    /// Two branches' values at one type.
    fn join(&mut self, ast: &mut Ast, a: &V, b: &V) -> Fail<(NodeId, NodeId, St)> {
        let both = |s: St| a.st == s && b.st == s;
        if a.st == b.st && !matches!(a.st, St::CInt | St::Unknown) {
            return Ok((a.node, b.node, a.st));
        }
        if a.st == St::Real || b.st == St::Real {
            let an = self.to_real(ast, a)?;
            let bn = self.to_real(ast, b)?;
            return Ok((an, bn, St::Real));
        }
        if a.st.exact() || b.st.exact() || both(St::CInt) {
            let an = self.to_int(ast, a)?;
            let bn = self.to_int(ast, b)?;
            let st = if both(St::Nat) { St::Nat } else { St::Int };
            return Ok((an, bn, st));
        }
        if let (St::M(_), St::CInt) = (a.st, b.st) {
            return Ok((a.node, b.node, a.st));
        }
        if let (St::CInt, St::M(_)) = (a.st, b.st) {
            return Ok((a.node, b.node, b.st));
        }
        Err(())
    }

    fn block(
        &mut self,
        ast: &mut Ast,
        stmts: &[NodeId],
        tail: Option<NodeId>,
        line: Line,
        env: &mut Env,
    ) -> Fail<V> {
        let mut out = Vec::new();
        for &s in stmts {
            out.push(self.stmt(ast, s, env)?);
        }
        if out.is_empty()
            && let Some(t) = tail
        {
            return self.ex(ast, t, env);
        }
        let (t, st) = match tail {
            Some(t) => {
                let mut v = self.ex(ast, t, env)?;
                if v.st == St::CInt {
                    v = V {
                        node: self.to_int(ast, &v)?,
                        st: St::Int,
                        k: 0,
                    };
                }
                (Some(v.node), v.st)
            }
            None => (None, St::Unknown),
        };
        let n = new(
            ast,
            NodeKind::Block {
                stmts: out,
                tail: t,
                broken_at: -1,
            },
            line,
        );
        Ok(V { node: n, st, k: 0 })
    }

    fn stmt(&mut self, ast: &mut Ast, id: NodeId, env: &mut Env) -> Fail<NodeId> {
        let line = line_of(ast, id);
        match ast.nodes[id].kind.clone() {
            NodeKind::VarDecl {
                is_var,
                is_const,
                names,
                ty,
                inits,
                ..
            } if names.len() == 1 && inits.len() == 1 => {
                let (node, st, nty) = match ty {
                    Some(t) if matches!(st_of(ast, t), St::Agg(_)) && holds_spec(ast, t, 0) => {
                        let node = self.spec_array(ast, inits[0], t, env)?;
                        (node, st_of(ast, t), Some(map_type(ast, t)?))
                    }
                    Some(t) => {
                        let v = self.ex(ast, inits[0], env)?;
                        let st = st_of(ast, t);
                        let node = self.coerce(ast, &v, st, Some(t))?;
                        (node, st, Some(map_type(ast, t)?))
                    }
                    None => match self.ex(ast, inits[0], env)? {
                        v => match v.st {
                            // An unconstrained constant in spec code is an int.
                            St::CInt => (self.to_int(ast, &v)?, St::Int, None),
                            St::Unknown => return Err(()),
                            s => (v.node, s, None),
                        },
                    },
                };
                let decl = new(
                    ast,
                    NodeKind::VarDecl {
                        is_var,
                        is_const,
                        is_global: false,
                        is_pub: false,
                        by_ref: false,
                        results: false,
                        names: names.clone(),
                        ns: String::new(),
                        ty: nty,
                        inits: vec![node],
                        doc: String::new(),
                    },
                    line,
                );
                env.vars.push((names[0].clone(), st));
                Ok(decl)
            }
            NodeKind::Return { vals, from, ns } if vals.len() <= 1 && from.is_empty() => {
                let ret = self.ret.ok_or(())?;
                let mut out = Vec::new();
                for v in vals {
                    let x = self.ex(ast, v, env)?;
                    out.push(self.coerce(ast, &x, ret, None)?);
                }
                Ok(new(
                    ast,
                    NodeKind::Return {
                        vals: out,
                        from,
                        ns,
                    },
                    line,
                ))
            }
            NodeKind::Assign {
                op: TType::Assign,
                lhs,
                rhs,
            } => {
                let NodeKind::Ident { name, .. } = &ast.nodes[lhs].kind else {
                    return Err(());
                };
                let st = env.get(name);
                if st == St::Unknown {
                    return Err(());
                }
                let x = self.ex(ast, rhs, env)?;
                let rhs = self.coerce(ast, &x, st, None)?;
                Ok(new(
                    ast,
                    NodeKind::Assign {
                        op: TType::Assign,
                        lhs,
                        rhs,
                    },
                    line,
                ))
            }
            NodeKind::IfExpr { .. } | NodeKind::Block { .. } | NodeKind::Call { .. } => {
                if let NodeKind::IfExpr {
                    cond,
                    then_b,
                    else_b,
                } = ast.nodes[id].kind.clone()
                {
                    let c = self.ex(ast, cond, env)?;
                    if c.st != St::Bool {
                        return Err(());
                    }
                    let a = self.ex(ast, then_b, env)?;
                    let a = V {
                        node: as_block(ast, a.node),
                        ..a
                    };
                    let b = match else_b {
                        Some(e) => {
                            let n = self.ex(ast, e, env)?.node;
                            Some(as_block(ast, n))
                        }
                        None => None,
                    };
                    return Ok(new(
                        ast,
                        NodeKind::IfExpr {
                            cond: c.node,
                            then_b: a.node,
                            else_b: b,
                        },
                        line,
                    ));
                }
                Ok(self.ex(ast, id, env)?.node)
            }
            _ => Err(()),
        }
    }

    /// An array literal of spec values bound to type t (proofs §4.6).
    fn spec_array(
        &mut self,
        ast: &mut Ast,
        init: NodeId,
        t: TypeId,
        env: &mut Env,
    ) -> Fail<NodeId> {
        let (t, _) = crate::runtime_contracts::unwrap_refined(ast, t);
        let TypeKind::Array { sub, .. } = ast.types[t].kind else {
            return Err(());
        };
        let NodeKind::ArrayLit {
            elems,
            fill_val: None,
            fill_count: None,
            cap_expr: None,
        } = ast.nodes[init].kind.clone()
        else {
            return Err(());
        };
        let est = st_of(ast, sub);
        let mut out = Vec::new();
        for e in elems {
            let x = self.ex(ast, e, env)?;
            out.push(self.coerce(ast, &x, est, Some(sub))?);
        }
        Ok(new(
            ast,
            NodeKind::ArrayLit {
                elems: out,
                fill_val: None,
                fill_count: None,
                cap_expr: None,
            },
            line_of(ast, init),
        ))
    }

    fn unary(&mut self, ast: &mut Ast, op: TType, e: NodeId, line: Line, env: &mut Env) -> Fail<V> {
        let x = self.ex(ast, e, env)?;
        let mk = |ast: &mut Ast, node: NodeId, st: St, k: i128| {
            let n = new(ast, NodeKind::Unary { op, expr: node }, line);
            V { node: n, st, k }
        };
        match op {
            TType::Not if x.st == St::Bool => Ok(mk(ast, x.node, St::Bool, 0)),
            TType::Minus => match x.st {
                St::CInt => Ok(mk(ast, x.node, St::CInt, -x.k)),
                St::F(_) | St::CFlt => Ok(mk(ast, x.node, x.st, 0)),
                St::Real => Ok(V {
                    node: self.call(ast, "x_rneg", vec![x.node], line),
                    st: St::Real,
                    k: 0,
                }),
                St::Int | St::Nat | St::M(_) => {
                    let h = self.to_int(ast, &x)?;
                    Ok(V {
                        node: self.call(ast, "x_neg", vec![h], line),
                        st: St::Int,
                        k: 0,
                    })
                }
                _ => Err(()),
            },
            TType::BitNot => match x.st {
                St::M(_) => Ok(mk(ast, x.node, x.st, 0)),
                St::Int | St::Nat | St::CInt => {
                    let h = self.to_int(ast, &x)?;
                    Ok(V {
                        node: self.call(ast, "x_not", vec![h], line),
                        st: St::Int,
                        k: 0,
                    })
                }
                _ => Err(()),
            },
            _ => Err(()),
        }
    }

    fn binary(
        &mut self,
        ast: &mut Ast,
        op: TType,
        l: NodeId,
        r: NodeId,
        line: Line,
        env: &mut Env,
    ) -> Fail<V> {
        let a = self.ex(ast, l, env)?;
        let b = self.ex(ast, r, env)?;
        let v = |node, st| V { node, st, k: 0 };
        let machine = |s: &mut Self, ast: &mut Ast, st: St| -> Fail<V> {
            let an = s.machine(&a)?;
            let bn = s.machine(&b)?;
            Ok(v(binary(ast, op, an, bn, line), st))
        };
        if matches!(op, TType::AndAnd | TType::OrOr) {
            if a.st != St::Bool || b.st != St::Bool {
                return Err(());
            }
            return machine(self, ast, St::Bool);
        }
        let float = |s: St| matches!(s, St::F(_));
        let real = a.st == St::Real
            || b.st == St::Real
            || (float(a.st) && matches!(b.st, St::Int | St::Nat | St::M(_)))
            || (float(b.st) && matches!(a.st, St::Int | St::Nat | St::M(_)))
            || (a.st == St::CFlt && matches!(b.st, St::Int | St::Nat | St::M(_)))
            || (b.st == St::CFlt && matches!(a.st, St::Int | St::Nat | St::M(_)));
        if is_cmp(op) {
            if real {
                let an = self.to_real(ast, &a)?;
                let bn = self.to_real(ast, &b)?;
                let c = self.call(ast, "x_rcmp", vec![an, bn], line);
                let z = int_lit(ast, 0, line);
                return Ok(v(binary(ast, op, c, z, line), St::Bool));
            }
            if a.st.integer() && b.st.integer() {
                let same_machine = matches!((a.st, b.st), (St::M(x), St::M(y)) if x == y);
                let both_const = a.st == St::CInt && b.st == St::CInt;
                // A constant strictly inside the other's range: the machine
                // comparison is exact and decides nothing (language §6.1).
                let inside = |m: St, k: i128| matches!(m, St::M(s) if { let (lo, hi) = storage_range(s); lo < k && k < hi });
                if same_machine
                    || (both_const && i64::try_from(a.k).is_ok() && i64::try_from(b.k).is_ok())
                    || (b.st == St::CInt && inside(a.st, b.k))
                    || (a.st == St::CInt && inside(b.st, a.k))
                {
                    return machine(self, ast, St::Bool);
                }
                let an = self.to_int(ast, &a)?;
                let bn = self.to_int(ast, &b)?;
                let c = self.call(ast, "x_cmp", vec![an, bn], line);
                let z = int_lit(ast, 0, line);
                return Ok(v(binary(ast, op, c, z, line), St::Bool));
            }
            if a.st.exact() || b.st.exact() {
                return Err(());
            }
            // A machine comparison, of operands this may not type.
            return machine(self, ast, St::Bool);
        }
        let (rop, iop) = match op {
            TType::Plus => (Some("x_radd"), Some("x_add")),
            TType::Minus => (Some("x_rsub"), Some("x_sub")),
            TType::Mul => (Some("x_rmul"), Some("x_mul")),
            TType::Div => (Some("x_rdiv"), Some("x_div")),
            TType::Mod => (None, Some("x_mod")),
            TType::BitAnd => (None, Some("x_and")),
            TType::BitOr => (None, Some("x_or")),
            TType::Xor => (None, Some("x_xor")),
            TType::Shl => (None, Some("x_shl")),
            TType::Shr => (None, Some("x_shr")),
            _ => return Err(()),
        };
        let bitwise = matches!(
            op,
            TType::BitAnd | TType::BitOr | TType::Xor | TType::Shl | TType::Shr
        );
        if real {
            let rop = rop.ok_or(())?;
            let an = self.to_real(ast, &a)?;
            let bn = self.to_real(ast, &b)?;
            return Ok(v(self.call(ast, rop, vec![an, bn], line), St::Real));
        }
        let fl = |s: St| matches!(s, St::F(_) | St::CFlt);
        if fl(a.st) || fl(b.st) {
            // IEEE 754 at its type (proofs §4.6); a constant adapts.
            let st = if float(a.st) { a.st } else { b.st };
            if !(fl(a.st) || a.st == St::CInt) || !(fl(b.st) || b.st == St::CInt) {
                return Err(());
            }
            return machine(self, ast, if fl(st) { st } else { St::F(false) });
        }
        if !(a.st.integer() && b.st.integer()) {
            return Err(());
        }
        if bitwise {
            // On machine operands alone they keep their machine meaning.
            let machine_only = match (a.st, b.st) {
                (St::M(_), St::M(_)) => true,
                (St::M(_), St::CInt) => true,
                (St::CInt, St::M(_)) => !matches!(op, TType::Shl | TType::Shr),
                _ => false,
            };
            if machine_only {
                let st = if let St::M(_) = a.st { a.st } else { b.st };
                return machine(self, ast, st);
            }
        }
        let an = self.to_int(ast, &a)?;
        let bn = self.to_int(ast, &b)?;
        Ok(v(
            self.call(ast, iop.ok_or(())?, vec![an, bn], line),
            St::Int,
        ))
    }

    fn cast(
        &mut self,
        ast: &mut Ast,
        e: NodeId,
        ty: TypeId,
        unchecked: bool,
        line: Line,
        env: &mut Env,
    ) -> Fail<V> {
        let x = self.ex(ast, e, env)?;
        let to = st_of(ast, ty);
        let v = |node, st| V { node, st, k: 0 };
        match to {
            St::Int | St::Nat | St::Real => Ok(v(self.coerce(ast, &x, to, None)?, to)),
            St::M(s) => match x.st {
                St::Int | St::Nat if unchecked => {
                    let bits = self.call(ast, "x_bits", vec![x.node], line);
                    let t = ast.int_types[s as usize];
                    Ok(v(cast(ast, bits, t, true, line), to))
                }
                St::Int | St::Nat => Ok(v(self.coerce(ast, &x, to, None)?, to)),
                St::Real => Err(()),
                _ => {
                    let n = self.machine(&x)?;
                    Ok(v(cast(ast, n, ty, unchecked, line), to))
                }
            },
            St::F(f32) => match x.st {
                St::Int | St::Nat | St::Real => {
                    let r = self.to_real(ast, &x)?;
                    let name = if f32 { "x_f32" } else { "x_f64" };
                    Ok(v(self.call(ast, name, vec![r], line), to))
                }
                _ => {
                    let n = self.machine(&x)?;
                    Ok(v(cast(ast, n, ty, unchecked, line), to))
                }
            },
            _ => {
                let n = self.machine(&x)?;
                Ok(v(cast(ast, n, ty, unchecked, line), to))
            }
        }
    }

    fn call_expr(
        &mut self,
        ast: &mut Ast,
        id: NodeId,
        callee: NodeId,
        args: Vec<NodeId>,
        line: Line,
        env: &mut Env,
    ) -> Fail<V> {
        let v = |node, st| V { node, st, k: 0 };
        let (name, qns) = match &ast.nodes[callee].kind {
            NodeKind::Ident { name, ns } => (name.clone(), ns.clone()),
            _ => {
                if needs_exact(ast, id, env) {
                    return Err(());
                }
                return Ok(v(id, St::Unknown));
            }
        };
        let usens = if qns.is_empty() {
            self.ns.clone()
        } else {
            qns.clone()
        };
        let (leaf, q, _) = split_name(&name, &usens);
        let (leaf, q) = (leaf.to_owned(), q.to_owned());
        // A spec function: its twin, compiled for this (proofs §4.6).
        if let Some(f) = find_spec(ast, &leaf, &q) {
            let tw = self.twin(ast, f)?;
            self.used = true;
            let params = ast.functions[f].params.clone();
            if params.len() != args.len() {
                return Err(());
            }
            let mut out = Vec::new();
            for (p, &a) in params.iter().zip(&args) {
                let x = self.ex(ast, a, env)?;
                let pst = p.ty.map_or(St::Unknown, |t| st_of(ast, t));
                if pst == St::Unknown {
                    return Err(());
                }
                out.push(self.coerce(ast, &x, pst, p.ty)?);
            }
            let ret =
                (ast.functions[f].rets.first().copied()).map_or(St::Unknown, |t| st_of(ast, t));
            let tname = ast.functions[tw].name.clone();
            let tns = ast.functions[tw].ns.clone();
            let c = new(
                ast,
                NodeKind::Ident {
                    name: tname,
                    ns: tns,
                },
                line,
            );
            let n = new(
                ast,
                NodeKind::Call {
                    callee: c,
                    tyargs: vec![],
                    args: out,
                    trailing: None,
                },
                line,
            );
            return Ok(v(n, ret));
        }
        let fns = ast.lookup_functions(&name, &usens).to_vec();
        let target = match fns.as_slice() {
            [f] if !ast.functions[*f].is_generic() => Some(*f),
            _ => None,
        };
        let Some(f) = target else {
            if needs_exact(ast, id, env) {
                return Err(());
            }
            return Ok(v(id, St::Unknown));
        };
        let params = ast.functions[f].params.clone();
        if params.len() < args.len() {
            return Err(());
        }
        let mut out = Vec::new();
        for (p, &a) in params.iter().zip(&args) {
            let x = self.ex(ast, a, env)?;
            let pst = p.ty.map_or(St::Unknown, |t| st_of(ast, t));
            out.push(match pst {
                St::M(_) => self.coerce(ast, &x, pst, p.ty)?,
                _ => self.machine(&x)?,
            });
        }
        let ret = match ast.functions[f].rets.as_slice() {
            [t] => st_of(ast, *t),
            _ => St::Unknown,
        };
        let n = new(
            ast,
            NodeKind::Call {
                callee,
                tyargs: vec![],
                args: out,
                trailing: None,
            },
            line,
        );
        Ok(v(n, ret))
    }

    /// Spec function f compiled to run (proofs §4.6): its values of spec
    /// type are handles.
    fn twin(&mut self, ast: &mut Ast, f: FnId) -> Fail<FnId> {
        if let Some(&t) = self.twins.get(&f) {
            return Ok(t);
        }
        let sf = ast.functions[f].clone();
        if !sf.generics.is_empty() || sf.rets.len() != 1 {
            return Err(());
        }
        let body = sf.body.ok_or(())?;
        let tw = ast.functions.len();
        let mut t = sf.clone();
        t.name = format!("\u{1f}spec_{}", sf.name);
        t.qname = Ast::qualified_name(&sf.ns, &t.name);
        t.cname = String::new();
        t.is_spec = true; // erased unless finished below
        t.is_rec = false;
        t.contracts.clear();
        t.by_block = None;
        t.specs.clear();
        t.body = None;
        t.broken = false;
        t.broken_sig = false;
        ast.functions.push(t);
        self.twins.insert(f, tw);
        let r = self.twin_body(ast, f, tw, body);
        match r {
            Ok(b) => {
                let mut params = sf.params.clone();
                for p in &mut params {
                    if let Some(t) = p.ty {
                        p.ty = Some(map_type(ast, t)?);
                    }
                    p.default_val = None;
                }
                let rets = vec![map_type(ast, sf.rets[0])?];
                let line = sf.line;
                let t = &mut ast.functions[tw];
                t.params = params;
                t.rets = rets;
                t.body = Some(b);
                t.is_spec = false;
                let name = t.name.clone();
                let decl = ast.new_node(NodeKind::FnDecl(tw), line);
                ast.topdecls.push(decl);
                ast.namespaces
                    .entry(sf.ns.clone())
                    .or_default()
                    .function_map
                    .entry(name)
                    .or_default()
                    .push(tw);
                Ok(tw)
            }
            Err(()) => {
                self.twins.remove(&f);
                Err(())
            }
        }
    }

    fn twin_body(&mut self, ast: &mut Ast, f: FnId, _tw: FnId, body: NodeId) -> Fail<NodeId> {
        let sf = ast.functions[f].clone();
        let mut env = Env::default();
        for p in &sf.params {
            let st = p.ty.map_or(St::Unknown, |t| st_of(ast, t));
            if st == St::Unknown {
                return Err(());
            }
            env.vars.push((p.name.clone(), st));
        }
        let ret = st_of(ast, sf.rets[0]);
        if ret == St::Unknown {
            return Err(());
        }
        let saved = (self.ns.clone(), self.ret);
        self.ns = sf.ns.clone();
        self.ret = Some(ret);
        let r = (|| {
            let NodeKind::Block { stmts, tail, .. } = ast.nodes[body].kind.clone() else {
                return Err(());
            };
            let line = line_of(ast, body);
            let mut out = Vec::new();
            for s in stmts {
                out.push(self.stmt(ast, s, &mut env)?);
            }
            let t = match tail {
                Some(t) => {
                    let v = self.ex(ast, t, &mut env)?;
                    Some(self.coerce(ast, &v, ret, sf.rets.first().copied())?)
                }
                None => None,
            };
            Ok(new(
                ast,
                NodeKind::Block {
                    stmts: out,
                    tail: t,
                    broken_at: -1,
                },
                line,
            ))
        })();
        (self.ns, self.ret) = saved;
        r
    }
}

fn as_block(ast: &mut Ast, n: NodeId) -> NodeId {
    if matches!(
        ast.nodes[n].kind,
        NodeKind::Block { .. } | NodeKind::IfExpr { .. }
    ) {
        return n;
    }
    let line = line_of(ast, n);
    new(
        ast,
        NodeKind::Block {
            stmts: vec![],
            tail: Some(n),
            broken_at: -1,
        },
        line,
    )
}

fn is_contract_block(ast: &Ast, b: NodeId) -> bool {
    let NodeKind::Block { stmts, tail, .. } = &ast.nodes[b].kind else {
        return false;
    };
    stmts.len() == 1
        && tail.is_none()
        && matches!(&ast.nodes[stmts[0]].kind, NodeKind::Call { callee, .. }
            if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == "\u{1f}contract"))
}

fn flt_text(ast: &Ast, id: NodeId) -> Option<String> {
    match &ast.nodes[id].kind {
        NodeKind::FltLit { attr, val } => Some(if attr.is_empty() {
            format!("{val:e}")
        } else {
            attr.clone()
        }),
        NodeKind::Unary {
            op: TType::Minus,
            expr,
        } => flt_text(ast, *expr).map(|t| format!("-{t}")),
        _ => None,
    }
}

fn find_spec(ast: &Ast, leaf: &str, ns: &str) -> Option<FnId> {
    let mut found = None;
    for (f, sf) in ast.functions.iter().enumerate() {
        if sf.is_spec && !sf.is_proof && sf.name == leaf && sf.body.is_some() && !sf.is_nested {
            if sf.ns == ns {
                return Some(f);
            }
            if sf.ns.is_empty() {
                found = Some(f);
            }
        }
    }
    found
}

fn global_st(ast: &Ast, name: &str, ns: &str) -> St {
    let Some(g) = ast.lookup_global(name, ns) else {
        return St::Unknown;
    };
    match &ast.nodes[g].kind {
        NodeKind::VarDecl { ty: Some(t), .. } => st_of(ast, *t),
        _ => St::Unknown,
    }
}

fn field_st(ast: &Ast, t: TypeId, name: &str) -> St {
    let mut t = t;
    while let Some(s) = ast.types[t].ref_sub() {
        t = s;
    }
    match &ast.types[t].kind {
        TypeKind::Struct { st, args, .. } if args.is_empty() => (ast.structs[*st].fields.iter())
            .find(|f| f.name == name)
            .and_then(|f| f.ty)
            .map_or(St::Unknown, |ft| st_of(ast, ft)),
        TypeKind::Array { .. } | TypeKind::Slice { .. } if name == "len" || name == "cap" => {
            St::M(IntStorage::I64)
        }
        _ => St::Unknown,
    }
}

fn elem_st(ast: &Ast, t: TypeId) -> St {
    let mut t = t;
    while let Some(s) = ast.types[t].ref_sub() {
        t = s;
    }
    match &ast.types[t].kind {
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => st_of(ast, *sub),
        _ => St::Unknown,
    }
}

/// An executable expression's type where it is plain.
fn infer(ast: &Ast, id: NodeId, env: &Env) -> St {
    match &ast.nodes[id].kind {
        NodeKind::IntLit { is_uns, .. } => St::M(if *is_uns {
            IntStorage::U64
        } else {
            IntStorage::I64
        }),
        NodeKind::FltLit { .. } => St::F(false),
        NodeKind::BoolLit(_) => St::Bool,
        NodeKind::Ident { name, ns } if ns.is_empty() => env.get(name),
        NodeKind::AsCast { ty, .. } => st_of(ast, *ty),
        NodeKind::Unary { op: TType::Not, .. } => St::Bool,
        NodeKind::Unary { expr, .. } => infer(ast, *expr, env),
        NodeKind::Binary { op, lhs, rhs } => {
            if is_cmp(*op) || matches!(op, TType::AndAnd | TType::OrOr) {
                return St::Bool;
            }
            let (a, b) = (infer(ast, *lhs, env), infer(ast, *rhs, env));
            if a == b { a } else { St::Unknown }
        }
        NodeKind::Call { callee, tyargs, .. } if tyargs.is_empty() => {
            if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                match ast.lookup_functions(name, ns) {
                    [f] if !ast.functions[*f].is_generic() => {
                        match ast.functions[*f].rets.as_slice() {
                            [t] => st_of(ast, *t),
                            _ => St::Unknown,
                        }
                    }
                    _ => St::Unknown,
                }
            } else {
                St::Unknown
            }
        }
        _ => St::Unknown,
    }
}

/// Whether the exact meaning of id may differ from its machine one: it does
/// integer arithmetic, compares integers of different types or a constant
/// beyond a type's range, mixes a float with an integer, or names a spec
/// value or function.
fn needs_exact(ast: &Ast, id: NodeId, env: &Env) -> bool {
    let mut found = false;
    scan(ast, id, env, &mut found);
    found
}

fn scan(ast: &Ast, id: NodeId, env: &Env, found: &mut bool) {
    if *found {
        return;
    }
    match &ast.nodes[id].kind {
        NodeKind::Binary { op, .. } if !matches!(op, TType::AndAnd | TType::OrOr) => {
            *found = true;
            return;
        }
        NodeKind::Unary {
            op: TType::Minus | TType::BitNot,
            expr,
        } if !matches!(
            ast.nodes[*expr].kind,
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. }
        ) =>
        {
            *found = true;
            return;
        }
        NodeKind::AsCast { ty, .. } if st_of(ast, *ty).exact() => {
            *found = true;
            return;
        }
        NodeKind::Ident { name, ns } if ns.is_empty() && env.get(name).exact() => {
            *found = true;
            return;
        }
        NodeKind::Call { callee, .. } => {
            if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                let (leaf, q, _) = split_name(name, ns);
                if find_spec(ast, leaf, q).is_some() {
                    *found = true;
                    return;
                }
            }
        }
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
        _ => {}
    }
    children(ast, id, |c| scan(ast, c, env, found));
}
