use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn named_result_copy_warning(&mut self, spec: FnSpecId) {
        let rets = self.ast.fnspecs[spec].rets.clone();
        let Some(body) = self.ast.fnspecs[spec].body else {
            return;
        };
        let sf = self.ast.fnspecs[spec].sf;
        for (j, &ret_ty) in rets.iter().enumerate() {
            if self.class_of(ret_ty) == SizeClass::Fixed {
                continue;
            }
            let mut ns = crate::clone::walk::NamedResultStop::default();
            if crate::clone::walk::named_result_of(self.ast, body, sf, rets.len(), j, Some(&mut ns))
                .is_some()
                || ns.at.is_none()
            {
                continue;
            }
            let at = ns.at.unwrap();
            let local_name = ns
                .local
                .map(|l| self.ast.vardefs[l].name.clone())
                .unwrap_or_default();
            self.warn(at, format!("`{local_name}` is copied on return rather than built where the result goes: {} (§7.3)", ns.why));
        }
    }

    /// An inferred result never carries excl: its right matches the
    /// returned expression up to append (§9.7).
    pub fn inferred_right(&mut self, ty: TypeId) -> TypeId {
        if !(matches!(self.ast.types[ty].kind, TypeKind::Ref { .. }) && self.ast.types[ty].excl) {
            return ty;
        }
        let mut t = self.ast.types[ty].clone();
        t.excl = false;
        let id = self.ast.types.len();
        self.ast.types.push(t);
        self.ast.surface.append_refs.insert(id);
        id
    }

    pub fn record_return(&mut self, tspec: FnSpecId, vals: &mut [Val], at: NodeId) {
        for v in vals.iter() {
            if v.ty == Some(self.fntype) {
                self.error(at, "function values cannot be returned (§7.6)");
            }
        }
        let inferredearlier = self.ast.fnspecs[tspec].rets_known
            && !self.ast.functions[self.ast.fnspecs[tspec].sf].has_rets;
        if !self.ast.fnspecs[tspec].rets_known {
            for v in vals.iter() {
                let ty = v.ty.unwrap_or(self.ast.void_type);
                if matches!(self.ast.types[ty].kind, TypeKind::Void) {
                    self.error(at, "cannot return a valueless expression");
                }
                let ty = self.inferred_right(ty);
                self.ast.fnspecs[tspec].rets.push(ty);
            }
            self.ast.fnspecs[tspec].rets_known = true;
            if self.ast.fnspecs[tspec].in_cycle {
                // At its first call into the cycle (§7.8).
                let joined = self.ast.fnspecs[tspec].joined_at;
                let at_line = if joined.line > 0 {
                    joined
                } else {
                    self.ast.nodes[at].line
                };
                self.no_inferred_ref_result(tspec, at_line);
            }
        } else if vals.len() != self.ast.fnspecs[tspec].rets.len() {
            let sf = self.ast.fnspecs[tspec].sf;
            let name = &self.ast.functions[sf].name;
            let n_expected = self.ast.fnspecs[tspec].rets.len();
            self.error(
                at,
                format!(
                    "returning {} value(s), function {name} has {n_expected}",
                    vals.len()
                ),
            );
        }
        let n_rets = self.ast.fnspecs[tspec].rets.len();
        if self.ast.fnspecs[tspec].record.ret_roots.len() < n_rets {
            self.ast.fnspecs[tspec]
                .record
                .ret_roots
                .resize(n_rets, RetRoot::default());
        }
        let ret_nodes = match &self.ast.nodes[at].kind {
            NodeKind::Return { vals, .. } => vals.clone(),
            _ => Vec::new(),
        };
        for (i, val) in vals.iter().enumerate() {
            let rt = self.ast.fnspecs[tspec].rets[i];
            let right_node = ret_nodes.get(i).copied().or_else(|| (i == 0).then_some(at));
            let right = right_node.and_then(|n| self.local_right(n)).unwrap_or(3) & 3;
            self.ast.fnspecs[tspec].record.ret_roots[i].right &= right;
            if let Some(p) = ret_nodes
                .get(i)
                .and_then(|&n| self.returned_param(tspec, n))
                && let Some(rr) = self.ast.fnspecs[tspec].record.ret_roots.get_mut(i)
                && !rr.params.contains(&p)
            {
                rr.params.push(p);
            }
            let isrs = self.ast.types[rt].is_ref_or_slice();
            let holder = !isrs && self.holds_plain_ref(rt);
            if (!isrs && !holder) || val.isnull {
                continue;
            }
            let mut roots = if holder {
                self.contents_of(val)
            } else {
                val.as_roots().clone()
            };
            for a in &mut roots.alts {
                a.from = None;
            }
            for a in &roots.alts {
                let root = a.root;
                if let Some(r) = root
                    && self.ast.vardefs[r].owner_spec == Some(tspec)
                {
                    let r_name = &self.ast.vardefs[r].name;
                    let extra = if inferredearlier {
                        format!(
                            "; the result type {} is inferred from an earlier return",
                            self.type_str(rt)
                        )
                    } else {
                        String::new()
                    };
                    self.error(at, format!("returning a reference rooted in {r_name}, which dies with this function (§9.2){extra}"));
                }
                if self.is_temp(root) {
                    self.error(at, "returning a reference into a temporary");
                }
            }
            let rr = &mut self.ast.fnspecs[tspec].record.ret_roots[i];
            rr.alts.add_roots(&roots);
            rr.writable = rr.writable && val.prov.writable;
            rr.byte_view = rr.byte_view || val.prov.byte_view;
            rr.fresh_view = rr.fresh_view || (isrs && val.prov.fresh_view);
            rr.set = true;
        }
    }

    pub fn ret_alt_val(
        &mut self,
        spec: FnSpecId,
        alt: &RootAlt,
        argvals: &[Val],
        t: TypeId,
        at: NodeId,
    ) -> Val {
        let mut m = Val {
            ty: Some(t),
            ..Default::default()
        };
        let in_prog = self.ast.fnspecs[spec].in_progress;
        let exact_flag = alt.exact && (alt.root.is_some() || !in_prog);
        m.set(alt.root, exact_flag, alt.from, alt.slotread);
        if let Some(first_alt) = m.prov.roots.alts.first_mut() {
            first_alt.classread = alt.classread;
            first_alt.projected = alt.projected;
        }
        m.prov.writable = true;
        let Some(root_vd) = alt.root else {
            return m;
        };
        if self.ast.vardefs[root_vd].is_global || self.ast.vardefs[root_vd].owner_spec.is_some() {
            return m;
        }
        let mut v = m.clone();
        let mut first = true;
        let n_params = self.ast.fnspecs[spec].params.len().min(argvals.len());
        for (p, a) in argvals.iter().take(n_params).enumerate() {
            let view_cls = self.view_class_of(spec, p);
            let view = self.projected_from(Some(root_vd), view_cls);
            let param_vd = self.ast.fnspecs[spec].params[p];
            let param_root = self.ref_root_of(param_vd);
            if !self.projected_from(Some(root_vd), param_root) && !view {
                continue;
            }
            let mut x = m.clone();
            let base = if view { view_cls } else { param_root };
            let arg_roots = if view {
                a.held.roots.clone()
            } else {
                let p_ty = self.ast.fnspecs[spec].arg_types[p];
                self.class_arg_roots(p_ty, a)
            };
            let ar = if let Some(b) = base {
                self.project_class(root_vd, b, &arg_roots)
            } else {
                arg_roots.clone()
            };
            let taken = if alt.exact || alt.projected {
                ar.clone()
            } else {
                TypeCheck::bounds(&ar)
            };
            x.take_alts(&taken);
            for xa in &mut x.prov.roots.alts {
                xa.slotread = alt.slotread && xa.slotread;
            }
            if alt.classread {
                for k in 0..x.prov.roots.alts.len() {
                    if k < ar.alts.len() {
                        x.prov.roots.alts[k].classread =
                            ar.alts[k].exact && self.is_class_root(ar.alts[k].root);
                    }
                }
            }
            let p_arg_ty = self.ast.fnspecs[spec].arg_types[p];
            let is_ros = self.ast.types[p_arg_ty].is_ref_or_slice();
            let fresh_from_a = if view {
                a.held.fresh_view
            } else {
                is_ros && a.prov.fresh_view
            };
            x.prov.fresh_view = fresh_from_a && !alt.slotread;
            x.prov.writable = if view {
                a.held.writable
            } else {
                a.prov.writable
            };
            x.prov.const_path = if view {
                a.held.const_path
            } else {
                a.prov.const_path
            };
            v = if first {
                x
            } else {
                self.merge_vals(&v, true, &x, true, at, true)
            };
            first = false;
            if !self.ast.fnspecs[spec].in_progress {
                break;
            }
        }
        v
    }

    /// The parameter of `spec` that return operand `n` names as it is.
    fn returned_param(&self, spec: FnSpecId, mut n: NodeId) -> Option<usize> {
        while let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            n = expr;
        }
        let NodeKind::Ident { .. } = self.ast.nodes[n].kind else {
            return None;
        };
        let vd = self.ast.nodes[n].vdef?;
        self.ast.fnspecs[spec].params.iter().position(|&p| p == vd)
    }
}
