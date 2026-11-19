//! Conversions between spec types, and expressions, blocks and statements.

use super::*;

impl Exact {
    pub(super) fn int_of(&mut self, ast: &mut Ast, v: &V) -> Fail<NodeId> {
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

    pub(super) fn const_handle(&mut self, ast: &mut Ast, k: i128, line: Line) -> NodeId {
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

    pub(super) fn real_of(&mut self, ast: &mut Ast, v: &V) -> Fail<NodeId> {
        let line = line_of(ast, v.node);
        match v.st {
            St::Real => Ok(v.node),
            St::Int | St::Nat | St::M(_) | St::CInt => {
                let h = self.int_of(ast, v)?;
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
    pub(super) fn machine(&mut self, v: &V) -> Fail<NodeId> {
        if v.st.exact() {
            return Err(());
        }
        Ok(v.node)
    }

    /// v converted to `to` where spec code passes, binds, assigns or
    /// returns it (proofs §4.6), its obligation checked.
    pub(super) fn coerce(
        &mut self,
        ast: &mut Ast,
        v: &V,
        to: St,
        to_ty: Option<TypeId>,
    ) -> Fail<NodeId> {
        let line = line_of(ast, v.node);
        match to {
            St::Int => self.int_of(ast, v),
            St::Nat => {
                if v.st == St::Nat || matches!(v.st, St::M(s) if s.is_unsigned()) {
                    return self.int_of(ast, v);
                }
                if v.st == St::CInt && v.k >= 0 {
                    return self.int_of(ast, v);
                }
                let h = self.int_of(ast, v)?;
                Ok(self.call(ast, "x_nat", vec![h], line))
            }
            St::Real => self.real_of(ast, v),
            St::M(s) => match v.st {
                St::Int | St::Nat => {
                    let code = int_lit(ast, storage_code(s), line);
                    let bits = self.call(ast, "x_to", vec![v.node, code], line);
                    let t = ast.int_types[s as usize];
                    Ok(cast(ast, bits, t, true, line))
                }
                St::M(f) if !widens(f, s) => {
                    let h = self.int_of(ast, v)?;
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
    pub(super) fn ex(&mut self, ast: &mut Ast, id: NodeId, env: &mut Env) -> Fail<V> {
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
    pub(super) fn join(&mut self, ast: &mut Ast, a: &V, b: &V) -> Fail<(NodeId, NodeId, St)> {
        let both = |s: St| a.st == s && b.st == s;
        if a.st == b.st && !matches!(a.st, St::CInt | St::Unknown) {
            return Ok((a.node, b.node, a.st));
        }
        if a.st == St::Real || b.st == St::Real {
            let an = self.real_of(ast, a)?;
            let bn = self.real_of(ast, b)?;
            return Ok((an, bn, St::Real));
        }
        if a.st.exact() || b.st.exact() || both(St::CInt) {
            let an = self.int_of(ast, a)?;
            let bn = self.int_of(ast, b)?;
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

    pub(super) fn block(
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
                        node: self.int_of(ast, &v)?,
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

    pub(super) fn stmt(&mut self, ast: &mut Ast, id: NodeId, env: &mut Env) -> Fail<NodeId> {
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
                    None => {
                        let v = self.ex(ast, inits[0], env)?;
                        match v.st {
                            // An unconstrained constant in spec code is an int.
                            St::CInt => (self.int_of(ast, &v)?, St::Int, None),
                            St::Unknown => return Err(()),
                            s => (v.node, s, None),
                        }
                    }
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
    pub(super) fn spec_array(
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
}
