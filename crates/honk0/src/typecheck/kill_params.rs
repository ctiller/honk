//! A shrink the body makes under what it stored behind a parameter: that
//! storage is the caller's and live until the function returns (§5.1, §9.6).

use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl TypeCheck<'_> {
    pub fn stored_behind_param(
        &mut self,
        c: NodeId,
        (op, what): (&str, &str),
        v: VarDefId,
        vd: VarDefId,
        t: TypeId,
        arrtype: Option<TypeId>,
    ) {
        // What a function stored behind its own `excl` parameter
        // stays there until it returns (§5.1, §9.6).
        // (Or a store this body made into another parameter's
        // storage, which is the caller's and live until return.)
        // (Only for a shrink the body makes itself.)
        let direct = !matches!(&self.ast.nodes[c].kind, NodeKind::Call { callee, .. }
            if matches!(self.ast.nodes[*callee].kind, NodeKind::Ident { .. }));
        let own_store_into = |this: &Self, cr: VarDefId| {
            let within = |l: Line, lo: Line, hi: Line| {
                l.file_idx == lo.file_idx
                    && (lo.line, lo.col) <= (l.line, l.col)
                    && (l.line, l.col) <= (hi.line, hi.col)
            };
            direct
                && this.cur_real_frame().sf.is_some_and(|sf| {
                    let (lo, hi) = (this.ast.functions[sf].line, this.ast.functions[sf].end);
                    // Not in a function nested in this one.
                    let nested = |l: Line| {
                        this.ast.functions.iter().enumerate().any(|(g, f)| {
                            g != sf
                                && f.is_nested
                                && within(f.line, lo, hi)
                                && within(l, f.line, f.end)
                        })
                    };
                    let Some(idxs) = this.stores_by_container.get(&cr) else {
                        return false;
                    };
                    idxs.iter().any(|&i| {
                        this.storeevents.get(i).is_some_and(|e| {
                            (e.root == Some(vd) || e.src == Some(vd))
                                && within(e.at, lo, hi)
                                && !nested(e.at)
                                && !nested_call_at(this.ast, e.at)
                                && !returns_between(this.ast, e.at, this.ast.nodes[c].line)
                        })
                    })
                })
        };
        // (A slice, or a reference to the slice slot the caller names.)
        let slot = matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
            || matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. }
                if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }));
        if self.ast.vardefs[v].is_param
            && (self.ast.types[t].excl
                || (slot
                    && self
                        .ref_root_of(v)
                        .is_some_and(|cr| own_store_into(self, cr))))
            && let Some(cr) = self.ref_root_of(v)
            && cr != vd
        {
            let mut where_line = Line::default();
            let from = self
                .live_event_base(v)
                .max(self.fields_emptied_since(v, cr, t, arrtype));
            // (Not the rebinding of the reference the shrink is
            // made through: that one is the borrow shrinking.)
            let shrink_path = match &self.ast.nodes[c].kind {
                NodeKind::Assign { lhs, .. } => Some(self.expr_str(*lhs)),
                _ => None,
            };
            let rebinds_it = |this: &Self, l: Line| {
                this.ast.nodes.iter().any(|n| {
                    n.line.file_idx == l.file_idx
                        && n.line.line == l.line
                        && matches!(&n.kind, NodeKind::Assign { op: crate::token::TType::DotAssign, lhs, .. }
                            if shrink_path.as_ref() == Some(&this.expr_str(*lhs)))
                })
            };
            if self.holder_may_point_into(
                (cr, vd),
                arrtype,
                from,
                Some(&mut where_line),
                None,
                None,
            ) && where_line.line > 0
                && !rebinds_it(self, where_line)
            {
                let where_str = self.where_line(where_line);
                let vn = self.holder_field_path(v, what);
                self.error(c, format!("cannot {op} {what} while {vn} is still used: a reference into it was stored there at {where_str} (§5.1)"));
            }
        }
    }

    /// Before the variables a shrink meets: the slots behind this function's
    /// reference-to-slice parameters, which it stored into itself (§3.8).
    pub fn stored_behind_slot_params(
        &mut self,
        c: NodeId,
        (op, what): (&str, &str),
        vd: VarDefId,
        arrtype: Option<TypeId>,
    ) {
        let Some(spec) = self.cur_real_frame().spec else {
            return;
        };
        for p in self.ast.fnspecs[spec].params.clone() {
            if let Some(t) = self.ast.vardefs[p].ty
                && matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. }
                    if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
            {
                self.stored_behind_param(c, (op, what), p, vd, t, arrtype);
            }
        }
    }

    /// A whole assignment to a field whose right-hand side names another
    /// field of the same holder `v`, which its shrink invalidates, reports
    /// that use (§4.4, §5.1).
    pub fn rhs_names_holder(&mut self, v: VarDefId) {
        let Some((rhs, lhs)) = self.rebuild_rhs else {
            return;
        };
        // Another field of the value assigned.
        let mut lb = lhs;
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[lb].kind {
            lb = obj;
        }
        if lb == lhs || self.ast.nodes[lb].vdef != Some(v) {
            return;
        }
        let name = self.ast.vardefs[v].name.clone();
        let assigned = self.expr_str(lhs);
        if let Some(path) = field_path_of(self.ast, rhs, &name, &assigned) {
            let shown = self.expr_str(path);
            let mut base = path;
            while let NodeKind::Dot { obj, .. } = self.ast.nodes[base].kind {
                base = obj;
            }
            let at = self.ast.nodes[base].line;
            self.error_line(
                at,
                format!("cannot use {shown} in the value assigned to {assigned} (§4.4, §5.1)"),
            );
        }
    }
}

impl TypeCheck<'_> {
    /// A whole assignment through reference `lhs` whose right-hand side
    /// rebinds `lhs` (`r = { r .= excl b; [..] }`): the value may not access
    /// the array or any reference to it, the one assigned through included
    /// (§4.4).
    pub fn rhs_rebinds_target(&mut self, lhs: NodeId, rhs: NodeId) {
        let NodeKind::Ident { name, .. } = &self.ast.nodes[lhs].kind else {
            return;
        };
        if !self.ast.nodes[lhs]
            .expr_type
            .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
        {
            return;
        }
        let (name, vd) = (name.clone(), self.ast.nodes[lhs].vdef);
        fn find(ast: &Ast, n: NodeId, name: &str, vd: Option<VarDefId>) -> Option<NodeId> {
            match &ast.nodes[n].kind {
                NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return None,
                NodeKind::Assign {
                    op: crate::token::TType::DotAssign,
                    lhs,
                    ..
                } if matches!(&ast.nodes[*lhs].kind, NodeKind::Ident { name: m, .. } if m == name)
                    && (vd.is_none()
                        || ast.nodes[*lhs].vdef.is_none()
                        || ast.nodes[*lhs].vdef == vd) =>
                {
                    return Some(*lhs);
                }
                _ => {}
            }
            let mut found = None;
            crate::clone::children(ast, n, |c| {
                if found.is_none() {
                    found = find(ast, c, name, vd);
                }
            });
            found
        }
        if let Some(at) = find(self.ast, rhs, &name, vd) {
            let line = self.ast.nodes[at].line;
            self.error_line(
                line,
                format!("cannot use {name} in the value assigned to {name}: a whole assignment's value may not rebind the reference it is assigned through (§4.4)"),
            );
        }
    }

    /// Where the stores behind parameter `v` (class `cr`) that may still
    /// be there begin: after each field of its pointee that can hold a view
    /// into `arr` was last emptied (`s.refs = []`), if every one was.
    pub fn fields_emptied_since(
        &mut self,
        v: VarDefId,
        cr: VarDefId,
        t: TypeId,
        arr: Option<TypeId>,
    ) -> usize {
        let TypeKind::Ref { sub, .. } = self.ast.types[t].kind else {
            return 0;
        };
        let st = self.load_type(sub);
        if !matches!(self.ast.types[st].kind, TypeKind::Struct { .. }) {
            return 0;
        }
        let si = self.get_struct_inst(st);
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        let fields = self.ast.structs[self.ast.structinsts[si].st].fields.clone();
        let mut since = 0;
        for (i, f) in fields.iter().enumerate() {
            let Some(ft) = ftypes.get(i).copied().flatten() else {
                continue;
            };
            if f.is_pad || !self.can_hold_view_into(ft, arr) {
                continue;
            }
            let path = format!(".{}", f.name);
            let last = self
                .cur
                .kills
                .iter()
                .filter(|k| k.container == Some(cr) && k.base == Some(v) && k.path == path)
                .map(|k| k.at)
                .max();
            match last {
                Some(at) => since = since.max(at),
                None => return 0,
            }
        }
        since
    }

    /// The field path of excl parameter class `root` that holds references
    /// its caller stored into that storage itself, other than the path
    /// `what` shrinks: `t.e` for `t.r`.
    pub fn caller_stored_holder(
        &mut self,
        spec: FnSpecId,
        root: VarDefId,
        what: &str,
    ) -> Option<String> {
        let p = self.ast.fnspecs[spec]
            .params
            .iter()
            .copied()
            .find(|&p| self.ref_root_of(p) == Some(root))?;
        let pt = self.ast.vardefs[p].ty?;
        let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind else {
            return None;
        };
        if !self.ast.types[pt].excl {
            return None;
        }
        // (A caller that owns it; a caller lent it judges its own call.)
        let from = self.ast.vardefs[root].class_from?;
        if self.is_class_root(Some(from))
            || !self.holder_may_point_into((from, from), None, 0, None, None, None)
        {
            return None;
        }
        let st = self.load_type(sub);
        if !matches!(self.ast.types[st].kind, TypeKind::Struct { .. }) {
            return None;
        }
        let si = self.get_struct_inst(st);
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        let fields = self.ast.structs[self.ast.structinsts[si].st].fields.clone();
        let pn = self.ast.vardefs[p].name.clone();
        fields.iter().enumerate().find_map(|(i, f)| {
            let ft = ftypes.get(i).copied().flatten()?;
            let path = format!("{pn}.{}", f.name);
            (!f.is_pad
                && path != what
                && (self.ast.types[ft].is_ref_or_slice() || self.holds_plain_ref(ft)))
            .then_some(path)
        })
    }

    /// The variable shrink `at` is made through (its receiver's base), and
    /// those its call passes, through which a callee's shrink is made.
    pub fn shrink_receivers(&self, at: NodeId) -> (Option<VarDefId>, Vec<VarDefId>) {
        let base = |mut b: NodeId| {
            while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } =
                self.ast.nodes[b].kind
            {
                b = obj;
            }
            self.ast.nodes[b].vdef
        };
        match &self.ast.nodes[at].kind {
            NodeKind::Call { callee, args, .. } => {
                let recv = match self.ast.nodes[*callee].kind {
                    NodeKind::Dot { obj, .. } => base(obj),
                    _ => None,
                };
                (
                    recv,
                    args.iter().filter_map(|&a| base(self.lent(a))).collect(),
                )
            }
            NodeKind::Assign { lhs, .. } => (base(*lhs), Vec::new()),
            _ => (None, Vec::new()),
        }
    }

    /// `p.f .= excl q` for parameters `p` and excl `q`: storage that outlives
    /// the call may not hold a borrow of an excl parameter (§9.7).
    pub fn excl_param_escape(&mut self, a: NodeId) {
        let NodeKind::Assign { lhs, rhs, .. } = self.ast.nodes[a].kind else {
            return;
        };
        let mut base = lhs;
        while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } =
            self.ast.nodes[base].kind
        {
            base = obj;
        }
        let r = self.lent(rhs);
        self.excl_capture_escape(lhs, base, rhs, r);
        let base_param = self.ast.nodes[base]
            .vdef
            .is_some_and(|v| self.ast.vardefs[v].is_param);
        if base == lhs || !base_param {
            return;
        }
        // (The right-hand side is checked after this.)
        let NodeKind::Ident { name, .. } = &self.ast.nodes[r].kind else {
            return;
        };
        let Some(q) = self
            .lookup_var(&name.clone(), "", None)
            .filter(|&v| self.ast.vardefs[v].is_param)
        else {
            return;
        };
        if self.ast.vardefs[q].ty.is_some_and(|t| {
            matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) && self.ast.types[t].excl
        }) {
            let (qn, ls) = (self.ast.vardefs[q].name.clone(), self.expr_str(lhs));
            let at = self.ast.nodes[r].line;
            self.error_line(at, format!("cannot store {qn}'s excl borrow in {ls}: a borrow of an excl parameter may not outlive the call (§9.7)"));
        }
    }
}

impl TypeCheck<'_> {
    /// In a nested function, `c .= excl x` for variables `c` and `x` it
    /// captures: storage that outlives the call may not hold the excl
    /// borrow of an exclusively captured variable (§9.7).
    fn excl_capture_escape(&mut self, lhs: NodeId, base: NodeId, rhs: NodeId, r: NodeId) {
        let f = self.cur_real_frame();
        let (Some(sf), Some(spec)) = (f.sf, f.spec) else {
            return;
        };
        if !self.ast.functions[sf].is_nested {
            return;
        }
        let excl = self.ast.nodes[rhs]
            .excl_at
            .or(self.ast.nodes[r].excl_at)
            .is_some();
        let NodeKind::Ident { name, .. } = &self.ast.nodes[r].kind else {
            return;
        };
        let name = name.clone();
        let captured = |tc: &Self, v: VarDefId| {
            let d = &tc.ast.vardefs[v];
            !d.is_global && !d.is_param && d.owner_spec.is_some() && d.owner_spec != Some(spec)
        };
        let base_name = match &self.ast.nodes[base].kind {
            NodeKind::Ident { name, .. } => Some(name.clone()),
            _ => None,
        };
        let target = match self.ast.nodes[base].vdef {
            Some(v) => Some(v),
            None => base_name.and_then(|n| self.lookup_var(&n, "", None)),
        };
        let Some(x) = self.lookup_var(&name, "", None) else {
            return;
        };
        if excl && target.is_some_and(|t| t != x && captured(self, t)) && captured(self, x) {
            let (xn, ls) = (self.ast.vardefs[x].name.clone(), self.expr_str(lhs));
            let at = self.ast.nodes[r].line;
            self.error_line(at, format!("cannot store {xn}'s excl borrow in {ls}: a borrow of an exclusively captured variable may not outlive the call (§9.7)"));
        }
    }
}

/// The first field path `x.f…` in `n` rooted at variable `x`, other than
/// the assigned path itself.
fn field_path_of(ast: &Ast, n: NodeId, x: &str, assigned: &str) -> Option<NodeId> {
    if let NodeKind::Dot { obj, .. } = &ast.nodes[n].kind {
        let mut b = *obj;
        while let NodeKind::Dot { obj, .. } = ast.nodes[b].kind {
            b = obj;
        }
        if matches!(&ast.nodes[b].kind, NodeKind::Ident { name, .. } if name == x)
            && !path_text(ast, n).is_some_and(|t| t == assigned)
        {
            return Some(n);
        }
    }
    let mut kids = Vec::new();
    crate::clone::children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| field_path_of(ast, c, x, assigned))
}

fn path_text(ast: &Ast, n: NodeId) -> Option<String> {
    match &ast.nodes[n].kind {
        NodeKind::Ident { name, .. } => Some(name.clone()),
        NodeKind::Dot { obj, name, .. } => Some(format!("{}.{name}", path_text(ast, *obj)?)),
        _ => None,
    }
}

/// Whether a call of a nested function is at `l`: the stores it applies
/// there are that function's.
fn nested_call_at(ast: &Ast, l: Line) -> bool {
    ast.nodes.iter().any(|n| {
        n.line == l
            && matches!(&n.kind, NodeKind::Call { callee, .. }
                if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. }
                    if ast.functions.iter().any(|f| f.is_nested && f.name == *name)))
    })
}

/// Whether a block holding `at` but not `shrink` returns after `at`: the
/// store there is on a path that never reaches the shrink.
fn returns_between(ast: &Ast, at: Line, shrink: Line) -> bool {
    let inside = |l: Line, lo: Line, hi: Line| {
        l.file_idx == lo.file_idx
            && (lo.line, lo.col) <= (l.line, l.col)
            && (l.line, l.col) <= (hi.line, hi.col)
    };
    ast.nodes.iter().any(|n| {
        let NodeKind::Block { stmts, tail, .. } = &n.kind else {
            return false;
        };
        inside(at, n.line, n.end)
            && !inside(shrink, n.line, n.end)
            && stmts.iter().chain(tail).any(|&s| {
                matches!(ast.nodes[s].kind, NodeKind::Return { .. })
                    && (ast.nodes[s].line.line, ast.nodes[s].line.col) > (at.line, at.col)
            })
    })
}
