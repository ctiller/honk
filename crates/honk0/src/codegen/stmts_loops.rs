use std::collections::BTreeSet;

use crate::ast::*;
use crate::diag::Line;
use crate::token::{IntStorage, TType};

use super::state::*;

fn is_fix_struct(cg: &CodeGen<'_>, t: Option<TypeId>) -> bool {
    t.is_some_and(|t| matches!(cg.ast.types[t].kind, TypeKind::Struct { .. }) && cg.is_fix(t))
}

fn bad_dup_type(cg: &CodeGen<'_>, t: TypeId) -> bool {
    !matches!(cg.ast.types[t].kind, TypeKind::Void)
        && (matches!(cg.ast.types[t].kind, TypeKind::Fn { .. })
            || !cg.is_fix(t)
            || cg.is_large_fixed(t))
}

fn is_prim_int(ast: &Ast, t: Option<TypeId>) -> bool {
    t.is_some_and(
        |tid| matches!(ast.types[tid].kind, TypeKind::PrimInt(is) if is != IntStorage::Varint),
    )
}

fn is_ref_or_slice(ast: &Ast, t: Option<TypeId>) -> bool {
    t.is_some_and(|tid| {
        matches!(
            ast.types[tid].kind,
            TypeKind::Ref { .. } | TypeKind::Slice { .. }
        )
    })
}

fn as_cast_info(node: &Node) -> Option<(NodeId, TypeId, bool)> {
    match node.kind {
        NodeKind::AsCast {
            expr,
            ty,
            unchecked,
        } => Some((expr, node.to_type.unwrap_or(ty), unchecked)),
        _ => None,
    }
}

fn collect_all_vdefs(ast: &Ast, n: NodeId, out: &mut BTreeSet<VarDefId>) {
    if let Some(vd) = ast.nodes[n].vdef
        && matches!(ast.nodes[n].kind, NodeKind::Ident { .. })
    {
        out.insert(vd);
    }
    crate::clone::walk::run_children(ast, n, |ch| collect_all_vdefs(ast, ch, out));
}

fn mark_path_root(ast: &Ast, mut n: NodeId, out: &mut BTreeSet<VarDefId>) {
    loop {
        match &ast.nodes[n].kind {
            NodeKind::Ident { .. } => {
                if let Some(vd) = ast.nodes[n].vdef {
                    out.insert(vd);
                }
                return;
            }
            NodeKind::Dot { obj, .. }
            | NodeKind::Index { obj, .. }
            | NodeKind::SliceExpr { obj, .. } => n = *obj,
            NodeKind::Unary { expr, .. } => n = *expr,
            _ => return collect_all_vdefs(ast, n, out),
        }
    }
}

fn block_stmts_tail(ast: &Ast, b: NodeId) -> (&[NodeId], Option<NodeId>) {
    match &ast.nodes[b].kind {
        NodeKind::Block { stmts, tail, .. } => (stmts.as_slice(), *tail),
        _ => unreachable!("expected Block"),
    }
}

fn is_ref_loop(ast: &Ast, nd: &Node) -> bool {
    matches!(nd.iter_kind, 2 | 3) && !nd.vdef.is_some_and(|v| ast.vardefs[v].copy_bind)
}

fn has_ref_pat(arms: &[MatchArm]) -> bool {
    arms.iter()
        .any(|a| a.pat.as_ref().is_some_and(|p| p.by_ref))
}

fn check_call_ref(ast: &Ast, nd: &Node, args: &[NodeId], out: &mut BTreeSet<VarDefId>) {
    let Some(ci) = &nd.call_info else { return };
    if !ci.fmt_specs.is_empty() {
        args.iter().for_each(|&a| collect_all_vdefs(ast, a, out));
    }
    for (i, &p) in ci.fv_params.iter().take(args.len()).enumerate() {
        if is_ref_or_slice(ast, ast.vardefs[p].ty) {
            mark_path_root(ast, args[i], out);
        }
    }
}

fn check_call_hoist(ast: &Ast, nd: &Node, args: &[NodeId], inner: &mut BTreeSet<VarDefId>) {
    let Some(ci) = &nd.call_info else { return };
    inner.extend(&ci.fv_params);
    let is_write = ci.builtin >= 0
        && (crate::builtins::builtin_by_kind(ci.builtin).flags & crate::builtins::BF_WRITE) != 0;
    if is_write && let Some(&first) = args.first() {
        mark_path_root(ast, first, inner);
    }
}

fn walk_refd(ast: &Ast, n: NodeId, out: &mut BTreeSet<VarDefId>) {
    let node = &ast.nodes[n];
    match &node.kind {
        NodeKind::Unary { op, expr } if *op == TType::BitAnd => mark_path_root(ast, *expr, out),
        NodeKind::VarDecl { by_ref, inits, .. } if *by_ref => {
            inits.iter().for_each(|&i| mark_path_root(ast, i, out))
        }
        NodeKind::Assign { op, rhs, .. } if *op == TType::DotAssign => {
            mark_path_root(ast, *rhs, out)
        }
        NodeKind::ForLoop { iter, .. } if is_ref_loop(ast, node) => mark_path_root(ast, *iter, out),
        NodeKind::MatchExpr { scrutinee, arms } if has_ref_pat(arms) => {
            mark_path_root(ast, *scrutinee, out)
        }
        NodeKind::Call { args, .. } => check_call_ref(ast, node, args, out),
        _ => {}
    }
    crate::clone::walk::run_children(ast, n, |ch| walk_refd(ast, ch, out));
}

fn walk_hoist(ast: &Ast, n: NodeId, inner: &mut BTreeSet<VarDefId>, cand_divs: &mut Vec<NodeId>) {
    let nd = &ast.nodes[n];
    match &nd.kind {
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
        NodeKind::VarDecl { .. } => inner.extend(&nd.defs),
        NodeKind::Assign { lhs, .. } | NodeKind::IncDec { lhs, .. } => {
            mark_path_root(ast, *lhs, inner)
        }
        NodeKind::ForLoop { .. } => inner.extend(nd.vdef.into_iter().chain(nd.idx_def)),
        NodeKind::MatchExpr { arms, .. } => inner.extend(arms.iter().filter_map(|a| a.binder)),
        NodeKind::Call { args, .. } => check_call_hoist(ast, nd, args, inner),
        _ => {}
    }
    cand_divs.push(n);
    crate::clone::walk::run_children(ast, n, |ch| walk_hoist(ast, ch, inner, cand_divs));
}

impl<'a> CodeGen<'a> {
    pub fn gen_block_inner(&mut self, b: NodeId, d: Dst, first: usize, exitscope: i32) {
        let region = self.mark_block_begin();
        let (stmts, tail) = block_stmts_tail(self.ast, b);
        let stmts_vec = stmts[first..].to_vec();
        for s in stmts_vec {
            self.gen_stmt(s);
        }
        if let Some(tail) = tail {
            let et = self.ast.nodes[tail].expr_type;
            let is_val = !self.is_void_t(et) && d.k != DstKind::Discard;
            if is_val && exitscope >= 0 {
                self.gen_exit_value(tail, exitscope as usize);
            } else if is_val {
                self.gen_any(tail, d);
            } else {
                self.gen_any(tail, Dst::discard());
            }
        }
        self.mark_loop_end(region);
    }

    pub fn gen_inline_args(&mut self, b: NodeId) -> usize {
        let (stmts, _) = block_stmts_tail(self.ast, b);
        let stmts_vec = stmts.to_vec();
        let mut n = 0;
        for s in stmts_vec {
            let nd = &self.ast.nodes[s];
            if !matches!(nd.kind, NodeKind::VarDecl { .. }) || !nd.inline_arg {
                break;
            }
            self.gen_stmt2(s);
            n += 1;
        }
        n
    }

    pub fn gen_stmt(&mut self, n: NodeId) {
        self.push_sc(SC_STMT);
        self.termjump = false;
        self.gen_stmt2(n);
        if self.termjump
            && let Some(last) = self.cscopes.last_mut()
        {
            last.saves.clear();
            last.defers.clear();
        }
        self.pop_sc();
        self.termjump = false;
    }

    pub fn open_loop(
        &mut self,
        bodyb: NodeId,
        cond: Option<NodeId>,
        binders: &[VarDefId],
        d: &Dst,
    ) -> OpenedLoop {
        let divs = self.hoist_divisors(bodyb, cond, binders);
        self.push_sc(SC_LOOP);
        let si = (self.cscopes.len() - 1) as i32;
        let (brk, cnt) = (self.lbl(), self.lbl());
        let sc = &mut self.cscopes[si as usize];
        sc.brklbl = brk;
        sc.cntlbl = cnt;
        self.enter_dst(si as usize, d);
        OpenedLoop::new(si, self.mark_loop_begin(), divs)
    }

    pub fn close_loop(&mut self, lp: &OpenedLoop) {
        let sc = &mut self.cscopes[lp.si as usize];
        let (usedbrk, brklbl) = (sc.usedbrk, sc.brklbl.clone());
        sc.reset_close();
        self.pop_sc();
        if usedbrk {
            self.l(format!("{brklbl}:;"));
        }
        self.mark_loop_end(lp.loopid);
        lp.divisors.iter().for_each(|k| {
            self.divmagic.remove(k);
        });
        self.termjump = false;
    }

    pub fn gen_loop_body<F: FnOnce(&mut Self)>(
        &mut self,
        condexit: F,
        bodyb: NodeId,
        d: Dst,
        forhead: &str,
        (cond, first): (Option<NodeId>, usize),
        binders: Vec<VarDefId>,
    ) {
        let lp = self.open_loop(bodyb, cond, &binders, &d);
        self.l([forhead, "for (;;) {"][forhead.is_empty() as usize]);
        self.ind += 1;
        condexit(self);
        let straight =
            self.straight_code(Some(bodyb)) && cond.is_none_or(|c| self.straight_code(Some(c)));
        self.cscopes[lp.si as usize].straight = straight;
        self.gen_body_copy(bodyb, lp.si, first);
        self.ind -= 1;
        self.l("}");
        self.close_loop(&lp);
    }

    pub fn straight_code(&self, n: Option<NodeId>) -> bool {
        let Some(n) = n else { return true };
        if matches!(
            self.ast.nodes[n].kind,
            NodeKind::While { .. }
                | NodeKind::ForLoop { .. }
                | NodeKind::LoopExpr { .. }
                | NodeKind::Call { .. }
                | NodeKind::Break(_)
                | NodeKind::Continue
                | NodeKind::Return { .. }
        ) {
            return false;
        }
        let mut ok = true;
        crate::clone::walk::run_children(self.ast, n, |ch| {
            if !self.straight_code(Some(ch)) {
                ok = false;
            }
        });
        ok
    }

    pub fn calls_recursive(&self, n: Option<NodeId>) -> bool {
        let Some(n) = n else { return false };
        let is_rec = |sp: FnSpecId| self.ast.functions[self.ast.fnspecs[sp].sf].is_rec;
        let mut rec = self.ast.nodes[n].call_info.as_ref().is_some_and(|ci| {
            ci.spec.is_some_and(is_rec) || ci.dispatch.iter().copied().any(is_rec)
        });
        if !rec {
            crate::clone::walk::run_children(self.ast, n, |ch| {
                if self.calls_recursive(Some(ch)) {
                    rec = true;
                }
            });
        }
        rec
    }

    pub fn in_straight_loop(&self) -> bool {
        self.cscopes
            .iter()
            .rev()
            .find_map(|sc| match sc.kind {
                SC_LOOP => Some(sc.straight),
                SC_FN => Some(false),
                _ => None,
            })
            .unwrap_or(false)
    }

    pub fn as_division(&self, n: NodeId) -> Option<Division> {
        let node = &self.ast.nodes[n];
        let (mut op, lhs, rhs, nonneg) = match node.kind {
            NodeKind::Binary { op, lhs, rhs } if matches!(op, TType::Div | TType::Mod) => {
                (op, lhs, rhs, node.nonneg)
            }
            NodeKind::Assign { op, lhs, rhs } if matches!(op, TType::DivEq | TType::ModEq) => {
                (op, lhs, rhs, false)
            }
            _ => return None,
        };
        op = [op, TType::Div][(op == TType::DivEq) as usize];
        op = [op, TType::Mod][(op == TType::ModEq) as usize];
        let mut t = self.ast.nodes[lhs].expr_type?;
        if node.pointee
            && let TypeKind::Ref { sub, .. } = self.ast.types[t].kind
        {
            t = sub;
        }
        Some(Division::new(op, t, rhs, nonneg))
    }

    pub fn loop_divisible(&mut self, dv: &Division) -> bool {
        let is_ok = match self.ast.types[dv.t].kind {
            TypeKind::PrimInt(is) => is != IntStorage::Varint && (is_unsigned(is) || dv.nonneg),
            _ => false,
        };
        let rt_ok = self.ast.nodes[dv.divisor]
            .expr_type
            .is_some_and(|rt| matches!(self.ast.types[rt].kind, TypeKind::PrimInt(_)));
        is_ok && rt_ok && !self.divisor_key(dv.divisor, None, None).is_empty()
    }

    pub fn narrow_division(&self, dv: &Division) -> bool {
        matches!(self.ast.types[dv.t].kind, TypeKind::PrimInt(is) if int_bits(is) <= 32)
    }

    pub fn division_key(
        &self,
        dv: &Division,
        root: Option<&mut Option<VarDefId>>,
        path: Option<&mut bool>,
    ) -> String {
        let k = self.divisor_key(dv.divisor, root, path);
        if self.narrow_division(dv) {
            format!("{k} u32")
        } else {
            k
        }
    }

    pub fn fixed_div_x<F: FnOnce(&mut Self) -> String>(
        &mut self,
        dv: &Division,
        l: &str,
        plain: F,
        line: Line,
    ) -> String {
        if !self.loop_divisible(dv) {
            return plain(self);
        }
        let key = self.division_key(dv, None, None);
        let Some(mg) = self.divmagic.get(&key).cloned() else {
            return plain(self);
        };
        let ct = self.ct(dv.t, true);
        let lc = format!("({ct})({l})");
        let (w, q_fn) =
            [("uint64_t", "gs_divu_q("), ("uint32_t", "gs_divu32_q(")][mg.narrow as usize];
        let q = format!("{q_fn}({w})({lc}), {}, {})", mg.magic, mg.more);
        let val = &mg.val;
        let fast = match dv.op {
            TType::Div => q.clone(),
            _ => format!("({w})({lc}) - {q} * {val}"),
        };
        let slow = match mg.zeronone {
            true => format!("(gs_divfail({}), 0)", self.loc_args(line)),
            false => plain(self),
        };
        format!(
            "({ct})({} != GS_DIVU_NONE ? {fast} : ({w})({slow}))",
            mg.more
        )
    }

    pub fn divisor_key(
        &self,
        n: NodeId,
        mut root: Option<&mut Option<VarDefId>>,
        mut path: Option<&mut bool>,
    ) -> String {
        if self.fillvalues.contains_key(&n) {
            return String::new();
        }
        let node = &self.ast.nodes[n];
        if let Some(vd) = node.vdef
            && matches!(node.kind, NodeKind::Ident { .. })
        {
            let vty = self.ast.vardefs[vd].ty;
            if is_prim_int(self.ast, vty) || is_fix_struct(self, vty) {
                if let Some(r) = root.as_deref_mut() {
                    *r = Some(vd);
                }
                if let Some(p) = path.as_deref_mut() {
                    *p = false;
                }
                return format!("v{vd}");
            }
        }
        if let NodeKind::Dot { obj, .. } = node.kind
            && node.is_field()
            && is_fix_struct(self, self.ast.nodes[obj].expr_type)
        {
            let k = self.divisor_key(obj, root.as_deref_mut(), path.as_deref_mut());
            if !k.is_empty() {
                if let Some(p) = path.as_deref_mut() {
                    *p = true;
                }
                return format!("{k}.{}", node.field_idx);
            }
        }
        if let Some((expr, ty, unchecked)) = as_cast_info(node) {
            let ct = self.ast.nodes[expr].expr_type;
            let ok_int = is_prim_int(self.ast, Some(ty)) && is_prim_int(self.ast, ct);
            if ok_int && self.ast.types[ty].ix.is_none() {
                let k = self.divisor_key(expr, root, path);
                if !k.is_empty() {
                    let sep = [" as ", " as! "][unchecked as usize];
                    let is_n = match self.ast.types[ty].kind {
                        TypeKind::PrimInt(is) => int_storage_name(is),
                        _ => "",
                    };
                    return format!("({k}{sep}{is_n})");
                }
            }
        }
        String::new()
    }

    pub fn divisor_value(&mut self, n: NodeId, ok: &mut String) -> String {
        let Some((expr, ty, unchecked)) = as_cast_info(&self.ast.nodes[n]) else {
            return self.gen_x(n);
        };
        if self.ast.types[ty].ix.is_some() {
            return self.gen_x(n);
        }
        let x = self.divisor_value(expr, ok);
        let st = self.ast.nodes[expr].expr_type.expect("expr type");
        let TypeKind::PrimInt(is) = self.ast.types[ty].kind else {
            return self.gen_x(n);
        };
        let st_is = match self.ast.types[st].kind {
            TypeKind::PrimInt(s) => s,
            _ => is,
        };
        if !unchecked && !self.t_eq(st, ty) {
            let (lo, hi) = int_range(is);
            let mut cond = String::new();
            if st_is == IntStorage::U64 {
                if is != IntStorage::U64 {
                    cond = format!("(uint64_t)({x}) <= {}ULL", hi as u64);
                }
            } else {
                let (slo, shi) = int_range(st_is);
                let lo_s = Self::int_str(lo);
                let hi_s = Self::int_str(hi);
                cond = match (slo < lo, shi > hi) {
                    (true, true) => format!("(int64_t)({x}) >= {lo_s} && (int64_t)({x}) <= {hi_s}"),
                    (true, false) => format!("(int64_t)({x}) >= {lo_s}"),
                    (false, true) => format!("(int64_t)({x}) <= {hi_s}"),
                    (false, false) => String::new(),
                };
            }
            if !cond.is_empty() {
                match ok.as_str() {
                    "1" => *ok = cond,
                    _ => *ok = format!("{ok} && {cond}"),
                };
            }
        }
        format!("({})({x})", Self::int_ct(is, true))
    }

    pub fn refd_locals(&mut self) -> BTreeSet<VarDefId> {
        let cur = self.curspec.expect("curspec");
        if self.refdspec == Some(cur) {
            return self.refdlocals.clone();
        }
        self.refdspec = Some(cur);
        self.refdlocals.clear();
        if let Some(body) = self.ast.fnspecs[cur].body {
            let mut out = BTreeSet::new();
            walk_refd(self.ast, body, &mut out);
            self.refdlocals = out;
        }
        self.refdlocals.clone()
    }

    pub fn hoist_divisors(
        &mut self,
        loopbody: NodeId,
        cond: Option<NodeId>,
        binders: &[VarDefId],
    ) -> Vec<String> {
        let mut added = Vec::new();
        let mut inner = binders.iter().copied().collect::<BTreeSet<_>>();
        let mut cand_divs = Vec::new();
        walk_hoist(self.ast, loopbody, &mut inner, &mut cand_divs);
        if let Some(c) = cond {
            walk_hoist(self.ast, c, &mut inner, &mut cand_divs);
        }
        let mut divs: Vec<_> = cand_divs
            .into_iter()
            .filter_map(|n| self.as_division(n))
            .collect();
        divs.retain(|dv| self.loop_divisible(dv));
        let refd = if self.curspec.is_some() {
            self.refd_locals()
        } else {
            BTreeSet::new()
        };

        for dv in divs {
            let (mut root, mut path) = (None, false);
            let key = self.division_key(&dv, Some(&mut root), Some(&mut path));
            let Some(rv) = root else { continue };
            let rd = &self.ast.vardefs[rv];
            let glob = rd.is_global || self.curspec.is_none();
            let names = if rd.is_global {
                &self.gnames
            } else {
                &self.vnames
            };
            let bad_local = !glob && (!self.vnames.contains_key(&rv) || refd.contains(&rv));
            let bad_glob = glob && (path || rd.is_var || !names.contains_key(&rv));
            let (dm, nrvo) = (&self.divmagic, &self.nrvo);
            let bad1 = rd.captured || rd.ref_write.is_some() || inner.contains(&rv);
            if bad1 || dm.contains_key(&key) || nrvo.contains_key(&rv) || bad_glob || bad_local {
                continue;
            }

            let mut ok = "1".to_string();
            let x = self.divisor_value(dv.divisor, &mut ok);
            let (v, m, more) = (self.t(), self.t(), self.t());
            let narrow = self.narrow_division(&dv);
            let (w, gen_fn) =
                [("uint64_t", "gs_divu_gen("), ("uint32_t", "gs_divu32_gen(")][narrow as usize];
            let m_rhs = if ok == "1" {
                format!("{gen_fn}{v}, &{more});")
            } else {
                format!("({ok}) ? {gen_fn}{v}, &{more}) : ({more} = GS_DIVU_NONE, 0);")
            };
            self.l(format!("uint8_t {more};"));
            self.l(format!("{w} {v} = ({w})({x});"));
            self.l(format!("{w} {m} = {m_rhs}"));
            self.divmagic.insert(
                key.clone(),
                DivMagic::new(v, m, more, narrow, narrow && ok == "1"),
            );
            added.push(key);
        }
        added
    }

    pub fn gen_break_path(&mut self, val: Option<NodeId>) {
        let mut si = None;
        for (i, s) in self.cscopes.iter().enumerate().rev() {
            if s.kind == SC_LOOP || s.kind == SC_BLOCK {
                si = Some(i);
                break;
            }
            if s.kind == SC_FN {
                break;
            }
        }
        let si = si.expect("break scope");
        if let Some(v) = val {
            self.gen_exit_value(v, si);
        }
        self.emit_exit_restores(si as i32);
        let brklbl = self.cscopes[si].brklbl.clone();
        self.cscopes[si].usedbrk = true;
        self.l(format!("goto {brklbl};"));
        self.termjump = true;
    }

    pub fn dup_local(&self, v: Option<VarDefId>) -> bool {
        let Some(v) = v else { return true };
        let vd = &self.ast.vardefs[v];
        vd.ty.is_some_and(|t| {
            self.is_fix(t)
                && !self.is_large_fixed(t)
                && !vd.captured
                && vd.reusable == 0
                && !self.nrvo.contains_key(&v)
        })
    }

    pub fn dupable(&self, n: Option<NodeId>) -> bool {
        let Some(n) = n else { return true };
        let nd = &self.ast.nodes[n];
        let bad_k = matches!(nd.kind, NodeKind::FunVal { .. } | NodeKind::FnDecl(_));
        let path = matches!(
            nd.kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
        );
        if bad_k || (!path && nd.expr_type.is_some_and(|t| bad_dup_type(self, t))) {
            return false;
        }
        let ok = match &nd.kind {
            NodeKind::VarDecl { .. } => nd.defs.iter().all(|&v| self.dup_local(Some(v))),
            NodeKind::ForLoop { .. } => self.dup_local(nd.vdef) && self.dup_local(nd.idx_def),
            NodeKind::MatchExpr { arms, .. } => arms.iter().all(|a| self.dup_local(a.binder)),
            _ => true,
        };
        let ci_ok = nd
            .call_info
            .as_ref()
            .is_none_or(|ci| ci.fv_params.iter().all(|&p| self.dup_local(Some(p))));
        let mut ch_ok = ok && ci_ok;
        crate::clone::walk::run_children(self.ast, n, |ch| ch_ok = ch_ok && self.dupable(Some(ch)));
        ch_ok
    }

    pub fn block_size(&self, f: NodeId) -> i32 {
        let nf = &self.ast.nodes[f];
        let NodeKind::ForLoop { body, .. } = nf.kind else {
            return 0;
        };
        if nf.strip_k == 0 && !nf.sum_red {
            return 0;
        }
        if !self.dup_local(nf.vdef) || !self.dup_local(nf.idx_def) || !self.dupable(Some(body)) {
            return 0;
        }
        if nf.strip_k != 0 {
            nf.strip_k
        } else {
            SUMBLOCK
        }
    }

    pub fn at_least_left(&self, ct: TypeId, hi: &str, ctr: &str, k: i32, fromzero: bool) -> String {
        let is = self.int_storage_of(ct);
        if int_bits(is) < 64 {
            return format!("(int64_t){hi} - (int64_t){ctr} >= {k}");
        }
        if is_unsigned(is) {
            return format!("{ctr} < {hi} && {hi} - {ctr} >= {k}");
        }
        if fromzero {
            return format!("{hi} - {ctr} >= {k}");
        }
        format!("{ctr} < {hi} && (uint64_t){hi} - (uint64_t){ctr} >= {k}")
    }

    pub fn gen_body_copy(&mut self, bodyb: NodeId, si: i32, first: usize) {
        let (stmts, tail) = block_stmts_tail(self.ast, bodyb);
        let stmts_vec = stmts[first..].to_vec();
        for s in stmts_vec {
            self.gen_stmt(s);
        }
        if let Some(tail) = tail {
            self.gen_stmt(tail);
        }
        let sc = self.cscopes[si as usize].clone();
        self.emit_restores(&sc);
        if self.cscopes[si as usize].usedcnt {
            let cntlbl = self.cscopes[si as usize].cntlbl.clone();
            self.l(format!("{cntlbl}:;"));
        }
    }
}
