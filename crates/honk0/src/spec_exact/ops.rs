//! Operators, casts, calls, and spec functions compiled to run.

use super::*;

impl Exact {
    pub(super) fn unary(
        &mut self,
        ast: &mut Ast,
        op: TType,
        e: NodeId,
        line: Line,
        env: &mut Env,
    ) -> Fail<V> {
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
                    let h = self.int_of(ast, &x)?;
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
                    let h = self.int_of(ast, &x)?;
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

    pub(super) fn binary(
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
                let an = self.real_of(ast, &a)?;
                let bn = self.real_of(ast, &b)?;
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
                let an = self.int_of(ast, &a)?;
                let bn = self.int_of(ast, &b)?;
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
            let an = self.real_of(ast, &a)?;
            let bn = self.real_of(ast, &b)?;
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
        let an = self.int_of(ast, &a)?;
        let bn = self.int_of(ast, &b)?;
        Ok(v(
            self.call(ast, iop.ok_or(())?, vec![an, bn], line),
            St::Int,
        ))
    }

    pub(super) fn cast(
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
                    let r = self.real_of(ast, &x)?;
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

    pub(super) fn call_expr(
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
    pub(super) fn twin(&mut self, ast: &mut Ast, f: FnId) -> Fail<FnId> {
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

    pub(super) fn twin_body(
        &mut self,
        ast: &mut Ast,
        f: FnId,
        _tw: FnId,
        body: NodeId,
    ) -> Fail<NodeId> {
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
