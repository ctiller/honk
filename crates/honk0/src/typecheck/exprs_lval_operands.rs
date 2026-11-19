use crate::ast::*;
use crate::builtins::{BF_MEMBER, BuiltinKind, builtin_by_kind};
use crate::token::TType;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn for_operands<F: FnMut(&mut Self, NodeId, HoldKind, Option<&'static str>)>(
        &mut self,
        n: NodeId,
        mut f: F,
    ) {
        let mut ops: Vec<(NodeId, HoldKind, Option<&'static str>)> = Vec::new();
        match &self.ast.nodes[n].kind {
            NodeKind::Call { callee, args, .. } => {
                let builtin = self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .map_or(-1, |ci| ci.builtin);
                let (member, render, rname) = if builtin >= 0 {
                    let bdef = builtin_by_kind(builtin);
                    (
                        bdef.flags & BF_MEMBER != 0,
                        matches!(
                            bdef.kind,
                            BuiltinKind::Print | BuiltinKind::Str | BuiltinKind::Format
                        ),
                        Some(bdef.name),
                    )
                } else {
                    (false, false, None)
                };
                let rname = if render { rname } else { None };
                let mut first = true;
                let mut get_k = || {
                    let k = if member && first {
                        HoldKind::Receiver
                    } else if render {
                        HoldKind::None
                    } else {
                        HoldKind::Value
                    };
                    first = false;
                    k
                };
                if let NodeKind::Dot { obj, .. } = self.ast.nodes[*callee].kind {
                    ops.push((obj, get_k(), rname));
                }
                for &a in args {
                    ops.push((a, get_k(), rname));
                }
            }
            NodeKind::Index { obj, idx } => {
                ops.push((*obj, HoldKind::Elems, None));
                ops.push((*idx, HoldKind::Value, None));
            }
            NodeKind::SliceExpr { obj, lo, hi, .. } => {
                ops.push((*obj, HoldKind::Elems, None));
                if let Some(lo_n) = *lo {
                    ops.push((lo_n, HoldKind::Value, None));
                }
                if let Some(hi_n) = *hi {
                    ops.push((hi_n, HoldKind::Value, None));
                }
            }
            NodeKind::Binary { lhs, rhs, .. } => {
                ops.push((*lhs, HoldKind::View, None));
                ops.push((*rhs, HoldKind::Value, None));
            }
            NodeKind::Assign { lhs, rhs, .. } => {
                ops.push((*lhs, HoldKind::Location, None));
                ops.push((*rhs, HoldKind::Value, None));
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => {
                ops.extend(elems.iter().map(|&e| (e, HoldKind::Value, None)));
                if let Some(fv) = *fill_val {
                    ops.push((fv, HoldKind::Value, None));
                }
                if let Some(fc) = *fill_count {
                    ops.push((fc, HoldKind::Value, None));
                }
                if let Some(ce) = *cap_expr {
                    ops.push((ce, HoldKind::Value, None));
                }
            }
            NodeKind::StructLit { inits, .. } => {
                ops.extend(inits.iter().map(|fi| (fi.val, HoldKind::Value, None)))
            }
            NodeKind::Return { vals, .. } => {
                ops.extend(vals.iter().map(|&v| (v, HoldKind::Value, None)))
            }
            NodeKind::VarDecl { inits, .. } => {
                ops.extend(inits.iter().map(|&i| (i, HoldKind::Value, None)))
            }
            NodeKind::Unary { expr, .. }
            | NodeKind::AsCast { expr, .. }
            | NodeKind::Dot { obj: expr, .. }
            | NodeKind::IncDec { lhs: expr, .. }
            | NodeKind::Break(Some(expr)) => ops.push((*expr, HoldKind::Value, None)),
            NodeKind::ForLoop { iter, .. }
                if !matches!(self.ast.nodes[*iter].kind, NodeKind::RangeExpr { .. }) =>
            {
                ops.push((*iter, HoldKind::Sequence, None));
            }
            _ => {}
        }
        for (ch, kind, render) in ops {
            f(self, ch, kind, render);
        }
    }

    pub fn operand_index(&mut self, parent: NodeId, child: NodeId, next: isize) -> isize {
        let u = if next >= 0 { next as usize } else { usize::MAX };
        let mut guess = None;
        if next >= 0 {
            match &self.ast.nodes[parent].kind {
                NodeKind::ArrayLit { elems, .. } if u < elems.len() => guess = Some(elems[u]),
                NodeKind::StructLit { inits, .. } if u < inits.len() => guess = Some(inits[u].val),
                NodeKind::Call { callee, args, .. } => {
                    let mut pos = u;
                    if matches!(self.ast.nodes[*callee].kind, NodeKind::Dot { .. }) {
                        pos = pos.wrapping_sub(1);
                    }
                    if pos < args.len() {
                        guess = Some(args[pos]);
                    }
                }
                _ => {}
            }
        }
        if guess == Some(child) {
            return next;
        }
        let mut idx = -1;
        let mut i = 0;
        self.for_operands(parent, |_, ch, _, _| {
            if ch == child {
                idx = i;
            }
            i += 1;
        });
        idx
    }

    pub fn descend(&mut self, n: NodeId) -> bool {
        if self.cur.nodepath.last().is_some_and(|last| last.node == n) {
            return false;
        }
        let idx = if self.cur.nodepath.is_empty() {
            -1
        } else {
            let last = *self.cur.nodepath.last().unwrap();
            self.operand_index(last.node, n, last.pos)
        };
        if idx >= 0
            && let Some(last) = self.cur.nodepath.last_mut()
        {
            last.pos = idx;
        }
        let frame = self.frames.len().saturating_sub(1);
        self.cur.nodepath.push(PathEntry {
            node: n,
            idx,
            pos: 0,
            discovering: false,
            frame,
        });
        true
    }

    pub fn ascend(&mut self, n: NodeId) {
        if let Some(e) = self.cur.nodepath.pop_if(|e| e.node == n)
            && e.idx >= 0
            && let Some(last) = self.cur.nodepath.last_mut()
        {
            last.pos = e.idx + 1;
        }
    }

    pub fn hold_as<F: FnMut(&mut Self, Held)>(
        &mut self,
        n: NodeId,
        v: &Val,
        kind: HoldKind,
        parent: NodeId,
        render: Option<&'static str>,
        f: &mut F,
    ) {
        let t = v.ty.expect("a checked value has a type");
        if kind == HoldKind::None {
            return;
        }
        match kind {
            HoldKind::Location => f(
                self,
                Held {
                    node: n,
                    v: v.clone(),
                    location: true,
                    render,
                    elems: false,
                    loop_node: None,
                    reread: false,
                    inplace: false,
                },
            ),
            HoldKind::Elems => {
                // The value held for an Index or SliceExpr is the container,
                // also when it is reached through a reference (`a[a.pop()]`
                // for `a: excl T[>..]&`, §5.1 rule 1).
                let mut d = v.clone();
                let mut ct = d.ty.unwrap();
                if is_plain_ref(&self.ast.types[ct])
                    && let TypeKind::Ref { sub, .. } = self.ast.types[ct].kind
                {
                    ct = sub;
                }
                let elem = match self.ast.types[ct].kind {
                    TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => Some(sub),
                    _ => None,
                };
                if let Some(elem) = elem {
                    let root = d.root(&self.ast.vardefs);
                    if self.is_temp(root) {
                        d.set(root, true, None, false);
                    }
                    let line = self.ast.nodes[n].line;
                    d.ty = Some(self.ast.slice_of(elem, line));
                    f(
                        self,
                        Held {
                            node: n,
                            v: d,
                            location: false,
                            render,
                            elems: true,
                            loop_node: None,
                            reread: false,
                            inplace: false,
                        },
                    );
                }
            }
            HoldKind::Receiver => {
                let builtin = self.ast.nodes[parent]
                    .call_info
                    .as_ref()
                    .map_or(-1, |ci| ci.builtin);
                let rt = if is_plain_ref(&self.ast.types[t]) {
                    match self.ast.types[t].kind {
                        TypeKind::Ref { sub, .. } => sub,
                        _ => t,
                    }
                } else {
                    t
                };
                let elem = match self.ast.types[rt].kind {
                    TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => Some(sub),
                    _ => None,
                };
                let mut held = v.clone();
                let is_tb = builtin == BuiltinKind::ToBytes as i32;
                let elems = is_tb || matches!(self.ast.types[rt].kind, TypeKind::Slice { .. });
                let line = self.ast.nodes[n].line;
                if elems {
                    if let Some(elem) = elem {
                        held.ty = Some(self.ast.slice_of(elem, line));
                    } else {
                        return;
                    }
                } else if !matches!(self.ast.types[held.ty.unwrap()].kind, TypeKind::Ref { .. }) {
                    held.ty = Some(self.ast.ref_to(rt, line, false));
                }
                let root = held.root(&self.ast.vardefs);
                if self.is_temp(root) && !is_ref_or_slice(&self.ast.types[t]) {
                    held.set(root, true, None, false);
                }
                f(
                    self,
                    Held {
                        node: n,
                        v: held,
                        location: false,
                        render,
                        elems,
                        loop_node: None,
                        reread: false,
                        inplace: false,
                    },
                );
            }
            HoldKind::Sequence => self.hold_for_sequence(parent, v, f),
            _ => {
                if is_ref_or_slice(&self.ast.types[t]) {
                    f(
                        self,
                        Held {
                            node: n,
                            v: v.clone(),
                            location: false,
                            render,
                            elems: false,
                            loop_node: None,
                            reread: false,
                            inplace: false,
                        },
                    );
                    return;
                }
                if kind == HoldKind::View
                    && matches!(self.ast.types[t].kind, TypeKind::Array { .. })
                    && self.class_of(t) != SizeClass::Fixed
                    && let TypeKind::Array { sub, .. } = self.ast.types[t].kind
                {
                    let mut view = v.clone();
                    let line = self.ast.nodes[n].line;
                    view.ty = Some(self.ast.slice_of(sub, line));
                    f(
                        self,
                        Held {
                            node: n,
                            v: view,
                            location: false,
                            render,
                            elems: true,
                            loop_node: None,
                            reread: false,
                            inplace: false,
                        },
                    );
                }
                if self.holds_plain_ref(t) {
                    let mut pointees = Vec::new();
                    self.ref_pointees(t, &mut pointees);
                    let mut held = v.clone();
                    let contents = self.contents_of(v);
                    held.take_alts(&contents);
                    let line = self.ast.nodes[n].line;
                    for pt in pointees {
                        let mut hv = held.clone();
                        hv.ty = Some(self.ast.ref_to(pt, line, false));
                        f(
                            self,
                            Held {
                                node: n,
                                v: hv,
                                location: false,
                                render,
                                elems: false,
                                loop_node: None,
                                reread: false,
                                inplace: false,
                            },
                        );
                    }
                }
            }
        }
    }

    pub fn hold_for_sequence<F: FnMut(&mut Self, Held)>(&mut self, fl: NodeId, v: &Val, f: &mut F) {
        let iter_kind = self.ast.nodes[fl].iter_kind;
        if iter_kind != IterKind::Array as i32 && iter_kind != IterKind::Slice as i32 {
            return;
        }
        let iter = match self.ast.nodes[fl].kind {
            NodeKind::ForLoop { iter, .. } => iter,
            _ => return,
        };
        fn unwrap_node(ast: &Ast, n: NodeId) -> NodeId {
            if let NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } = ast.nodes[n].kind
                && matches!(
                    ast.nodes[expr].kind,
                    NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
                )
                && let Some(et) = ast.nodes[expr].expr_type
                && !matches!(ast.types[et].kind, TypeKind::Ref { .. })
            {
                return expr;
            }
            n
        }
        let path = unwrap_node(self.ast, iter);
        if !matches!(self.ast.nodes[path].kind, NodeKind::Ident { .. }) {
            let mut seq = v.clone();
            if let Some(st) = seq.ty
                && is_plain_ref(&self.ast.types[st])
                && let TypeKind::Ref { sub, .. } = self.ast.types[st].kind
                && !matches!(self.ast.types[sub].kind, TypeKind::Slice { .. })
            {
                seq = self.decay_ref(&seq);
            }
            if let Some(st) = seq.ty {
                if !matches!(self.ast.types[st].kind, TypeKind::Array { .. }) {
                    let mut hv = seq;
                    for a in &mut hv.prov.roots.alts {
                        if self.is_temp(a.root) {
                            a.exact = true;
                        }
                    }
                    f(
                        self,
                        Held {
                            node: iter,
                            v: hv,
                            location: false,
                            render: None,
                            elems: false,
                            loop_node: Some(fl),
                            reread: false,
                            inplace: false,
                        },
                    );
                } else if self.class_of(st) != SizeClass::Resizable
                    && let TypeKind::Array { sub, .. } = self.ast.types[st].kind
                {
                    let line = self.ast.nodes[iter].line;
                    seq.ty = Some(self.ast.slice_of(sub, line));
                    let mut hv = seq;
                    for a in &mut hv.prov.roots.alts {
                        if self.is_temp(a.root) {
                            a.exact = true;
                        }
                    }
                    f(
                        self,
                        Held {
                            node: iter,
                            v: hv,
                            location: false,
                            render: None,
                            elems: false,
                            loop_node: Some(fl),
                            reread: false,
                            inplace: false,
                        },
                    );
                }
            }
        }
        let mut n = path;
        while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } = self.ast.nodes[n].kind {
            if let Some(expr_type) = self.ast.nodes[n].expr_type
                && is_ref_or_slice(&self.ast.types[expr_type])
                && let Some(ov) = self.nodevals.get(&obj).cloned()
            {
                let mut slot = self.decay_ref(&ov);
                slot.prov.byte_view = false;
                let loaded = self.load_type(expr_type);
                let line = self.ast.nodes[n].line;
                slot.ty = Some(self.ast.slice_of(loaded, line));
                let mut hv = slot;
                for a in &mut hv.prov.roots.alts {
                    if self.is_temp(a.root) {
                        a.exact = true;
                    }
                }
                f(
                    self,
                    Held {
                        node: n,
                        v: hv,
                        location: false,
                        render: None,
                        elems: false,
                        loop_node: Some(fl),
                        reread: true,
                        inplace: false,
                    },
                );
            }
            n = unwrap_node(self.ast, obj);
        }
    }

    pub fn held_operands<F: FnMut(&mut Self, Held)>(&mut self, mut f: F) {
        let nodepath = self.cur.nodepath.clone();
        for (k, e) in nodepath.iter().enumerate() {
            let is_last = k + 1 == nodepath.len();
            let is_call = matches!(self.ast.nodes[e.node].kind, NodeKind::Call { .. });
            let own = e.discovering || (is_last && is_call);
            let mut i = 0;
            self.for_operands(e.node, |this, ch, kind, _| {
                let at = i;
                i += 1;
                if at >= e.pos {
                    return;
                }
                let cv = match this.nodevals.get(&ch).cloned() {
                    Some(v) => v,
                    None => return,
                };
                if Some(ch) == this.cur.renderarg && this.cur.rendering.is_some() {
                    let rendering = this.cur.rendering;
                    this.hold_as(ch, &cv, HoldKind::View, e.node, rendering, &mut f);
                    if Some(ch) == this.cur.renderwhere {
                        let mut where_val = cv.clone();
                        let line = this.ast.nodes[ch].line;
                        if let Some(wt) = where_val.ty {
                            where_val.ty = Some(this.ast.ref_to(wt, line, false));
                        }
                        f(
                            this,
                            Held {
                                node: ch,
                                v: where_val,
                                location: false,
                                render: rendering,
                                elems: false,
                                loop_node: None,
                                reread: false,
                                inplace: false,
                            },
                        );
                    }
                    for w in this.cur.renderwalks.clone() {
                        let mut walked = w;
                        let line = this.ast.nodes[ch].line;
                        if let Some(wt) = walked.ty {
                            walked.ty = Some(this.ast.ref_to(wt, line, false));
                        }
                        f(
                            this,
                            Held {
                                node: ch,
                                v: walked,
                                location: false,
                                render: rendering,
                                elems: false,
                                loop_node: None,
                                reread: false,
                                inplace: true,
                            },
                        );
                    }
                    return;
                }
                if own {
                    return;
                }
                this.hold_as(ch, &cv, kind, e.node, None, &mut f);
            });
        }
    }

    pub fn later_operands<F: FnMut(&mut Self, NodeId, usize)>(&mut self, mut f: F) {
        let nodepath = self.cur.nodepath.clone();
        for k in 0..nodepath.len() {
            let e = nodepath[k];
            let last = k + 1 == nodepath.len();
            // While a part of an interpolated literal renders, the parts
            // after it are what is still to come (§3.7).
            let mut ops = Vec::new();
            self.for_operands(e.node, |_, ch, _, _| ops.push(ch));
            let rendering_part = self
                .literal_parts_from(e.node)
                .and(self.cur.rendering)
                .and(self.cur.renderarg)
                .filter(|p| ops.contains(p));
            let mut after_part = false;
            for (at, &ch) in ops.iter().enumerate() {
                if let Some(part) = rendering_part {
                    if after_part {
                        f(self, ch, e.frame);
                    }
                    after_part |= ch == part;
                    continue;
                }
                let at_i = at as isize;
                if at_i > e.pos || (last && at_i == e.pos) {
                    f(self, ch, e.frame);
                }
            }
            // A call's trailing block runs inside the call, after its
            // arguments: what it names is named later in the statement
            // (§5.1), and live across the call's excl lends (§9.6).
            if let NodeKind::Call {
                trailing: Some(t), ..
            } = self.ast.nodes[e.node].kind
                && (last || nodepath[k + 1].node != t)
            {
                f(self, t, e.frame);
            }
            if !last {
                let next_node = nodepath[k + 1].node;
                self.after_head(e.node, next_node, &mut |this, p| {
                    f(this, p, e.frame);
                });
            }
        }
    }

    pub fn after_head<F: FnMut(&mut Self, NodeId)>(&mut self, n: NodeId, next: NodeId, f: &mut F) {
        match self.ast.nodes[n].kind.clone() {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                if next == cond {
                    f(self, then_b);
                    if let Some(eb) = else_b {
                        f(self, eb);
                    }
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                if next == scrutinee {
                    for arm in arms {
                        if let Some(b) = arm.body {
                            f(self, b);
                        }
                    }
                }
            }
            NodeKind::ForLoop { iter, body, .. } => {
                let r_lo_hi = if let NodeKind::RangeExpr { lo, hi } = self.ast.nodes[iter].kind {
                    Some((lo, hi))
                } else {
                    None
                };
                if let Some((lo, hi)) = r_lo_hi {
                    if next == lo {
                        f(self, hi);
                    }
                    if next == iter || next == lo || next == hi {
                        f(self, body);
                    }
                } else if next == iter {
                    f(self, body);
                }
            }
            NodeKind::While { cond, body } if next == cond => {
                f(self, body);
            }
            _ => {}
        }
    }

    /// For a call rendering an interpolated literal, the operand its parts
    /// start at (`format`'s builder comes first).
    fn literal_parts_from(&self, c: NodeId) -> Option<usize> {
        let NodeKind::Call { callee, .. } = &self.ast.nodes[c].kind else {
            return None;
        };
        let surface = &self.ast.surface;
        if surface.fliterals.contains(&c) {
            return Some(0);
        }
        if !surface.fliteral_at.contains_key(&self.ast.nodes[c].line) {
            return None;
        }
        match &self.ast.nodes[*callee].kind {
            NodeKind::Ident { name, .. } if name == "print" => Some(0),
            NodeKind::Ident { name, .. } if name == "format" => Some(1),
            _ => None,
        }
    }
}
