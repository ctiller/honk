use crate::ast::*;
use crate::diag::Line;
use crate::token::{IntStorage, TType};

use super::state::*;

impl<'a> CodeGen<'a> {
    pub fn enter_dst(&mut self, si: usize, d: &Dst) {
        self.cscopes[si].dst = d.clone();
        if d.k == DstKind::Stack {
            let open = self.openat.get(&d.s).copied().unwrap_or(0);
            let sc = &mut self.cscopes[si];
            (sc.open0, sc.topat, sc.topind) = (open, self.body.len(), self.ind as i32);
        }
    }

    pub fn declare_top0(&mut self, at: usize, indent: i32, name: &str, stk: &str) {
        let (sp, top) = (" ".repeat((indent.max(0) as usize) * 4), self.top(stk));
        let line = format!("{sp}uint8_t *{name} = {top};\n");
        self.body.insert_str(at, &line);
        self.cscopes
            .iter_mut()
            .filter(|s| s.topat > at)
            .for_each(|s| s.topat += line.len());
    }

    pub fn scope_top0(&mut self, si: usize) -> String {
        if self.cscopes[si].top0.is_empty() {
            let (n, sc) = (self.t(), &self.cscopes[si]);
            let (at, ind, stk) = (sc.topat, sc.topind, sc.dst.s.clone());
            self.cscopes[si].top0 = n.clone();
            self.declare_top0(at, ind, &n, &stk);
        }
        self.cscopes[si].top0.clone()
    }

    pub fn dst_top0(&mut self, i: usize) -> String {
        if self.dsttop0.len() <= i {
            self.dsttop0.resize(i + 1, String::new());
        }
        if self.dsttop0[i].is_empty() {
            let (n, stk) = (self.t(), format!("gs_dst{i}"));
            self.dsttop0[i] = n.clone();
            self.declare_top0(0, 1, &n, &stk);
        }
        self.dsttop0[i].clone()
    }

    pub fn nrvo_bound_at(&self, val: NodeId, stk: &str, lenlv: &str) -> Option<NrvoDest> {
        self.ast.nodes[val]
            .vdef
            .filter(|_| matches!(self.ast.nodes[val].kind, NodeKind::Ident { .. }))
            .and_then(|vd| self.nrvo.get(&vd))
            .filter(|nd| nd.inlined && nd.stk == stk && nd.lenlv == lenlv)
            .cloned()
    }

    pub fn exit_start(&mut self, val: NodeId, stk: &str, lenlv: &str, open0: i32) -> String {
        if self.openat.get(stk).copied().unwrap_or(0) <= open0
            || self.nrvo_bound_at(val, stk, lenlv).is_some()
        {
            return String::new();
        }
        let s = self.t();
        let top = self.top(stk);
        self.l(format!("uint8_t *{s} = {top};"));
        s
    }

    pub fn land_value(&mut self, stk: &str, top0: &str, start: &str, t: TypeId, lenlv: &str) {
        let (n, top, topw) = (self.t(), self.top(stk), self.top_w(stk));
        self.l(format!("if ({start} != {top0}) {{"));
        self.ind += 1;
        self.l(format!("int64_t {n} = (int64_t)({top} - {start});"));
        self.l(format!("memmove({top0}, {start}, (size_t){n});"));
        self.l(format!("{topw} = {top0} + {n};"));
        if self.is_frame_obj(t) {
            let th = self.fo_tail_hdr(t, lenlv);
            self.l(format!("{th}.base = {top0} + ({th}.base - {start});"));
        }
        self.ind -= 1;
        self.l("}");
    }

    pub fn gen_exit_value(&mut self, val: NodeId, si: usize) {
        let d = self.cscopes[si].dst.clone();
        if d.k == DstKind::Branch {
            return self.gen_branch(val, d.when, d.s, d.exitscope);
        }
        if d.k != DstKind::Stack || self.nrvo_bound_at(val, &d.s, &d.lenlv).is_none() {
            self.no_self_rel_copy(val);
        }
        let start = if d.k == DstKind::Stack {
            self.exit_start(val, &d.s, &d.lenlv, self.cscopes[si].open0)
        } else {
            String::new()
        };
        let t = d.t.or(self.ast.nodes[val].expr_type).unwrap_or(0);
        self.gen_any(val, d.clone());
        if !start.is_empty() {
            let top0 = self.scope_top0(si);
            self.land_value(&d.s, &top0, &start, t, &d.lenlv);
        }
    }

    pub fn bind_local(&mut self, d: VarDefId, init: Option<NodeId>, forlocal: bool) {
        if self.refalias.contains_key(&d) {
            self.aliasbound.insert(d);
            return;
        }
        let mut name = self.local_name(d);
        let t = self.ast.vardefs[d].ty.expect("d.ty");
        if self.is_root(t) {
            let sl = init.expect("root init");
            let NodeKind::StructLit { inits, .. } = &self.ast.nodes[sl].kind else {
                unreachable!()
            };
            let TypeKind::Struct { inst: Some(si), .. } = self.ast.types[t].kind else {
                unreachable!()
            };
            let inits = inits.clone();
            let ct = self.ct(t, true);
            self.l(format!("{ct} {name} = {{ 0 }};"));
            let st_id = self.ast.structinsts[si].st;
            for (i, &c) in self.ast.vardefs[d].components.clone().iter().enumerate() {
                let pos = self.ast.nodes[sl]
                    .field_indices
                    .iter()
                    .position(|&fi| fi == i);
                let c_init = pos.and_then(|k| inits.get(k).map(|x| x.val));
                self.bind_local(c, c_init, forlocal);
                let (c_ty, c_ln, c_name) = (
                    self.ast.vardefs[c].ty.unwrap(),
                    self.ast.vardefs[c].line,
                    self.ast.vardefs[c].name.clone(),
                );
                let r = if matches!(self.ast.types[c_ty].kind, TypeKind::Ref { .. }) {
                    format!("&{}", self.var_loc(c).s)
                } else {
                    let mut tmp = Node::new(
                        NodeKind::Ident {
                            name: c_name,
                            ns: String::new(),
                        },
                        c_ln,
                    );
                    tmp.vdef = Some(c);
                    tmp.expr_type = Some(c_ty);
                    let id_node = self.ast.nodes.len();
                    self.ast.nodes.push(tmp);
                    self.gen_ref_val(id_node, self.ast.nodes[sl].line)
                };
                let fname = Self::sanitize(&self.ast.structs[st_id].fields[i].name);
                self.l(format!("{name}.{fname} = {r};"));
            }
            return;
        }
        if self.is_resz(t) || self.is_bytes_t(t) {
            self.stkpending = None;
            let dst = self.decl_stack_local(d, forlocal);
            let frozen = self.stkpending.take();
            self.gen_construct(init.expect("resz/bytes init"), &dst.s, dst.t, &dst.lenlv);
            self.stkfrozen.extend(frozen);
            return;
        }
        if self.large_fixed_on_stack(t) {
            self.fixed_local(t, &mut name, "", forlocal);
            self.vnames.insert(d, name.clone());
            if let Some(init) = init {
                self.gen_any(init, Dst::lvalue(&name, Some(t)));
            }
            return;
        }
        let Some(init) = init else {
            let vct = self.var_ct(d);
            return self.l(format!("{vct} {name};"));
        };
        if self.pref_var(d) {
            let pv = self.gen_pref_val(init);
            return self.l(format!("gs_pref {name} = {pv};"));
        }
        let (nk, tk) = (&self.ast.nodes[init].kind, &self.ast.types[t].kind);
        let in_place = self.is_ctl(init)
            || matches!(nk, NodeKind::Call { .. })
            || (matches!(nk, NodeKind::SliceExpr { .. }) && matches!(tk, TypeKind::Slice { .. }))
            || (matches!(nk, NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. })
                && self.has_rel_ref(t));
        let ct = self.ct(t, true);
        if self.is_rel_ref(t) || in_place || self.is_static_limited(t) {
            self.l(format!("{ct} {name};"));
            if self.is_rel_ref(t) {
                let (gx, rv, ln) = (
                    self.gen_x(init),
                    self.rel_value(init),
                    self.ast.nodes[init].line,
                );
                let p = format!("(uint8_t *)&{name}");
                return self.emit_rel_store_at(&p, t, &gx, ln, true, rv);
            }
            if in_place {
                return self.gen_any(init, Dst::lvalue(&name, Some(t)));
            }
            if !self.gen_into_limited(init, t, &name, false) {
                let x = self.gen_xd(init, t);
                self.l(format!("{name} = {x};"));
            }
            return;
        }
        let x = self.gen_xd(init, t);
        self.l(format!("{ct} {name} = {x};"));
    }

    pub fn decl_stack_local(&mut self, d: VarDefId, forlocal: bool) -> Dst {
        let (name, t) = (self.local_name(d), self.ast.vardefs[d].ty.expect("d.ty"));
        let resz = self.is_resz(t);
        if resz {
            self.emit_core_types();
        }
        let is_nrvo = self.nrvo.contains_key(&d);
        let stk = if is_nrvo {
            let (stk, prefix, ls, inlined) = {
                let nd = &self.nrvo[&d];
                (nd.stk.clone(), nd.prefix, nd.ls, nd.inlined)
            };
            if resz {
                if prefix {
                    let (pref, top) = (self.t(), self.top(&stk));
                    self.nrvo.get_mut(&d).unwrap().pref = pref.clone();
                    self.l(format!("uint8_t *{pref} = {top};"));
                    self.bump(&stk, &Self::prefix_bytes(ls).to_string());
                }
                self.nrvo.get_mut(&d).unwrap().hdr = name.clone();
            }
            if !inlined {
                *self.openat.entry(stk.clone()).or_default() += 1;
            }
            stk
        } else if self.ast.vardefs[d].reusable == 0 {
            let stk = self.alloc_stk_frozen(forlocal);
            if self.ast.vardefs[d].is_var {
                self.stkpending = None;
            }
            stk
        } else {
            self.alloc_stk(forlocal)
        };
        self.vstk.insert(d, stk.clone());
        let own = !is_nrvo;
        if !resz {
            let top = self.top(&stk);
            self.l(format!("uint8_t *{name} = {top};"));
            if own {
                self.save_base(forlocal, &stk, &name);
            }
            return Dst::stack(stk, Some(t), "");
        }
        let (hdr_base, lenlv) = if self.is_frame_obj(t) {
            let ct = self.ct(t, true);
            self.l(format!("{ct} {name};"));
            (format!("{}.base", self.fo_tail_hdr(t, &name)), name.clone())
        } else {
            let top = self.top(&stk);
            self.l(format!("gs_rhdr {name} = {{ {top}, 0 }};"));
            (format!("{name}.base"), format!("{name}.len"))
        };
        if own {
            self.save_base(forlocal, &stk, &hdr_base);
        }
        if self.ast.vardefs[d].reusable != 0 {
            let flstk = self.alloc_stk(forlocal);
            let (fln, fl_top) = (self.unique2(&format!("{name}_fl")), self.top(&flstk));
            self.l(format!("gs_rhdr {fln} = {{ {fl_top}, 0 }};"));
            self.save_base(forlocal, &flstk, &format!("{fln}.base"));
            self.vpool.insert(d, (fln, flstk));
        }
        Dst::stack(stk, Some(t), lenlv)
    }

    pub fn gen_pref_val(&mut self, n: NodeId) -> String {
        if self.is_ctl(n) {
            let t = self.t();
            self.l(format!("gs_pref {t};"));
            let mut d = Dst::lvalue(&t, self.ast.nodes[n].expr_type);
            d.pool = true;
            self.gen_any(n, d);
            return t;
        }
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            if let Some(vd) = self.ast.nodes[expr].vdef.filter(|&v| {
                matches!(self.ast.nodes[expr].kind, NodeKind::Ident { .. })
                    && self.ast.vardefs[v].reusable != 0
            }) {
                let pl = self
                    .vpool
                    .get(&vd)
                    .or_else(|| self.gpools.get(&vd))
                    .cloned();
                let Some((p0, p1)) = pl else {
                    return self.v_name(vd);
                };
                let (t, hlv, vstk) = (self.t(), self.hdr_lv(vd), self.v_stk_of(vd));
                self.l(format!("gs_pref {t} = {{ &{hlv}, {vstk}, &{p0}, {p1} }};"));
                return t;
            }
            let lv = self.gen_loc(expr);
            let bad = !lv.ispref
                || !lv
                    .t
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
            if bad {
                self.fail(
                    self.ast.nodes[n].line,
                    "cannot form a reusable pool reference here",
                );
            }
            return lv.s;
        }
        if let Some(vd) = self.ast.nodes[n].vdef.filter(|&v| {
            matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) && self.pref_var(v)
        }) {
            let vname = self.v_name(vd);
            return if self.fvptr.contains(&vd) {
                format!("(*{vname})")
            } else {
                vname
            };
        }
        self.fail(
            self.ast.nodes[n].line,
            "cannot form a reusable pool reference from this expression",
        );
    }

    pub fn gen_rel_assign(&mut self, lv: Loc, lval: NodeId, rhs: NodeId, ln: Line) {
        let (t, rv, mut f) = (lv.t.expect("lv.t"), self.gen_x(rhs), self.rel_value(rhs));
        if let NodeKind::Dot { obj, .. } = self.ast.nodes[lval].kind
            && self.ast.nodes[lval].is_field()
        {
            let ht = self.ast.nodes[obj]
                .expr_type
                .map(|t| self.un_plain_ref(t))
                .unwrap_or(0);
            if let TypeKind::Struct { inst: Some(si), .. } = self.ast.types[ht].kind
                && self.is_fix(ht)
            {
                let fi = self.ast.nodes[lval].field_idx as usize;
                let off = self.struct_layout(si).offs[fi];
                f.apart = self.rel_slot_apart(t, ht, off);
            }
        }
        let addr = self.bytes_addr_of(&lv);
        self.emit_rel_store_at(&addr, t, &rv, ln, true, f);
    }

    pub fn gen_rebind(&mut self, a: NodeId, lv: Loc) {
        let (lval, rhs) = match self.ast.nodes[a].kind {
            NodeKind::Assign { lhs, rhs, .. } => (lhs, rhs),
            _ => unreachable!(),
        };
        let t = lv.t.expect("lv.t");
        if self.is_rel_ref(t) {
            return self.gen_rel_assign(lv, lval, rhs, self.ast.nodes[a].line);
        }
        assert!(lv.val);
        if matches!(self.ast.nodes[rhs].kind, NodeKind::NullLit) {
            let s = if self.is_resz(self.un_plain_ref(t)) {
                format!("GS_MEMZERO(&{}, sizeof({}));", lv.s, lv.s)
            } else {
                format!("{} = NULL;", lv.s)
            };
            return self.l(s);
        }
        let val_str = if lv.ispref {
            self.gen_pref_val(rhs)
        } else {
            self.gen_x(rhs)
        };
        self.l(format!("{} = {val_str};", lv.s));
    }

    fn forward_channel(
        &mut self,
        ct: TypeId,
        rt: TypeId,
        ch: &Dst,
        opened_stks: &mut Vec<String>,
        arr: &mut Loc,
    ) -> Dst {
        if self.t_eq(ct, rt) {
            let mut d = ch.clone();
            if d.k == DstKind::Discard {
                let mut tv = self.t();
                self.fixed_local(rt, &mut tv, "", false);
                d = Dst::lvalue(tv, None);
            }
            return d;
        }
        if matches!(self.ast.types[ct].kind, TypeKind::Variant { .. }) && self.is_bytes_t(ct) {
            self.inc_open_at(&ch.s);
            opened_stks.push(ch.s.clone());
            return self.variant_behind_tag(ct, rt, ch);
        }
        let mut stk = String::new();
        if self.is_resz(ct) {
            let h = self.rz_temp(ct, &mut stk);
            let lenlv = self.rz_len_lv(ct, &h);
            *arr = self.rz_temp_loc(ct, &h, &stk);
            Dst::stack(stk, Some(ct), lenlv)
        } else if self.is_bytes_t(ct) {
            arr.t = Some(ct);
            arr.s = self.bytes_temp(&mut stk);
            arr.stk = stk.clone();
            Dst::stack(stk, Some(ct), "")
        } else {
            arr.t = Some(ct);
            arr.val = true;
            let mut tv = self.t();
            self.fixed_local(ct, &mut tv, "", false);
            arr.s = tv.clone();
            Dst::lvalue(tv, Some(ct))
        }
    }

    fn ret_chan_dst(&self, rt: TypeId, stk: &str, rl: &str, r: &str) -> Dst {
        if self.is_resz(rt) {
            Dst::stack(stk, Some(rt), rl)
        } else if self.is_bytes_t(rt) {
            Dst::stack(stk, None, "")
        } else if self.needs_result_location(rt) {
            Dst::lvalue(r, Some(rt))
        } else {
            Dst::discard()
        }
    }

    pub fn gen_forward(&mut self, c: NodeId, rets: &[TypeId], chans: &[Dst]) -> Vec<String> {
        let mut dsts = Vec::with_capacity(rets.len());
        let mut arrived: Vec<Loc> = vec![Loc::default(); rets.len()];
        let mut opened_stks: Vec<String> = Vec::new();
        let ret_types = self.ast.nodes[c]
            .call_info
            .as_ref()
            .unwrap()
            .ret_types
            .clone();

        for i in 0..rets.len() {
            let (rt, ch, arr) = (rets[i], &chans[i], &mut arrived[i]);
            dsts.push(self.forward_channel(ret_types[i], rt, ch, &mut opened_stks, arr));
        }

        let d0 = dsts[0].clone();
        let res = self.emit_call(c, d0, Some(&mut dsts));
        opened_stks.iter().for_each(|stk| self.dec_open_at(stk));

        let ln = self.ast.nodes[c].line;
        let mut vals = vec![String::new(); rets.len()];
        for i in 0..rets.len() {
            let (rt, r) = (rets[i], res.get(i).cloned().unwrap_or_default());
            if let Some(lv_t) = arrived[i].t {
                let mut lv = arrived[i].clone();
                if !self.is_resz(lv_t) && !r.is_empty() {
                    lv.s = r;
                }
                if self.is_bytes_t(rt) {
                    let (s, lenlv) = (&chans[i].s, &chans[i].lenlv);
                    self.construct_from_loc(lv, rt, s, lenlv, ln);
                } else {
                    vals[i] = self.load_loc(lv, rt, ln);
                }
            } else if !self.is_bytes_t(rt) {
                vals[i] = if !r.is_empty() { r } else { dsts[i].s.clone() };
            }
        }
        vals
    }

    pub fn gen_normal_return(&mut self, vals: &[NodeId]) {
        let (sp, cret) = (
            self.curspec.expect("curspec"),
            self.cur_info().expect("curinfo").cret,
        );
        let sp_rets = self.ast.fnspecs[sp].rets.clone();
        let mut retv = String::new();

        if vals.len() == 1
            && sp_rets.len() > 1
            && matches!(self.ast.nodes[vals[0]].kind, NodeKind::Call { .. })
        {
            let v0 = vals[0];
            let ret_types = &self.ast.nodes[v0].call_info.as_ref().unwrap().ret_types;
            if ret_types.len() == sp_rets.len() {
                let (mut chans, mut starts) = (
                    Vec::with_capacity(sp_rets.len()),
                    Vec::with_capacity(sp_rets.len()),
                );
                for (i, &rt) in sp_rets.iter().enumerate() {
                    let (dst, rl, r) = (
                        format!("gs_dst{i}"),
                        format!("(*gs_rl{i})"),
                        format!("(*gs_r{i})"),
                    );
                    chans.push(self.ret_chan_dst(rt, &dst, &rl, &r));
                    let st = if self.is_bytes_t(rt) {
                        self.exit_start(v0, &dst, "", 0)
                    } else {
                        String::new()
                    };
                    starts.push(st);
                }
                let fixed = self.gen_forward(v0, &sp_rets, &chans);
                for (i, &rt) in sp_rets.iter().enumerate() {
                    if !self.is_bytes_t(rt) {
                        if i as i32 == cret {
                            retv = fixed[i].clone();
                        } else if !self.needs_result_location(rt) {
                            self.l(format!("*gs_r{i} = {};", fixed[i]));
                        }
                    }
                    if !starts[i].is_empty() {
                        let top0 = self.dst_top0(i);
                        let (dst, rl) = (format!("gs_dst{i}"), format!("(*gs_rl{i})"));
                        self.land_value(&dst, &top0, &starts[i], rt, &rl);
                    }
                }
                return self.epilogue(&retv);
            }
        }

        assert_eq!(vals.len(), sp_rets.len());
        for (i, &rt) in sp_rets.iter().enumerate() {
            let (val, dst) = (vals[i], format!("gs_dst{i}"));
            let vdef = self.ast.nodes[val]
                .vdef
                .filter(|_| matches!(self.ast.nodes[val].kind, NodeKind::Ident { .. }));
            let named = vdef.and_then(|v| self.nrvo.get(&v).cloned());
            let direct = named
                .as_ref()
                .is_some_and(|nd| !nd.inlined && nd.stk == dst);
            let is_resz_case = self.is_resz(rt) || (self.emiter && i == 0);
            if is_resz_case || self.is_bytes_t(rt) {
                if direct {
                    let vd = vdef.unwrap();
                    if is_resz_case {
                        let hlv = self.hdr_lv(vd);
                        let field = if self.is_frame_obj(rt) {
                            hlv
                        } else {
                            format!("{hlv}.len")
                        };
                        self.l(format!("*gs_rl{i} = {field};"));
                    } else if self.is_resz(self.ast.vardefs[vd].ty.expect("vd.ty")) {
                        self.emit_nrvo_finish(&named.unwrap());
                    }
                    continue;
                }
                self.no_self_rel_copy(val);
                let lenlv = if is_resz_case {
                    format!("(*gs_rl{i})")
                } else {
                    String::new()
                };
                let start = self.exit_start(val, &dst, &lenlv, 0);
                self.gen_construct(val, &dst, Some(rt), &lenlv);
                if !start.is_empty() {
                    let top0 = self.dst_top0(i);
                    self.land_value(&dst, &top0, &start, rt, &lenlv);
                }
                continue;
            }
            if self.needs_result_location(rt) {
                self.gen_any(val, Dst::lvalue(format!("(*gs_r{i})"), Some(rt)));
            } else if i as i32 == cret {
                let (tv, ct) = (self.t(), self.ct(rt, true));
                retv = tv.clone();
                self.l(format!("{ct} {tv};"));
                self.gen_any(val, Dst::lvalue(&tv, Some(rt)));
            } else {
                let mut tv = self.t();
                self.fixed_local(rt, &mut tv, "", false);
                self.gen_any(val, Dst::lvalue(&tv, Some(rt)));
                self.l(format!("*gs_r{i} = {tv};"));
            }
        }
        self.epilogue(&retv);
    }

    pub fn emit_prefix_patch(
        &mut self,
        pref: &str,
        ls: IntStorage,
        stk: &str,
        count: &str,
        elems: &str,
    ) {
        if ls != IntStorage::Varint {
            self.emit_len_check(ls, count);
            let ct = Self::int_ct(ls, true);
            return self.l(format!("*({ct} *){pref} = ({ct})({count});"));
        }
        self.l(format!("if (({count}) < 128) {{"));
        self.ind += 1;
        self.l(format!("*{pref} = (uint8_t)({count});"));
        self.ind -= 1;
        self.l("} else {");
        self.ind += 1;
        let (tmp, ms, top, topw) = (self.t(), self.t(), self.top(stk), self.top_w(stk));
        self.l(format!("uint8_t {tmp}[10];"));
        self.l(format!(
            "int64_t {ms} = gs_uleb_write({tmp}, (uint64_t)({count}));"
        ));
        self.l(format!(
            "memmove(({elems}) + {ms} - 1, {elems}, (size_t)({top} - ({elems})));"
        ));
        self.l(format!("GS_MEMCPY({pref}, {tmp}, (size_t){ms});"));
        self.l(format!("{topw} += {ms} - 1;"));
        self.ind -= 1;
        self.l("}");
    }

    pub fn emit_nrvo_finish(&mut self, nd: &NrvoDest) {
        if nd.hdr.is_empty() {
            return;
        }
        if nd.fo {
            return self.l(format!("{} = {};", nd.lenlv, nd.hdr));
        }
        if !nd.prefix {
            return self.l(format!("{} = {}.len;", nd.lenlv, nd.hdr));
        }
        self.emit_prefix_patch(
            &nd.pref,
            nd.ls,
            &nd.stk,
            &format!("{}.len", nd.hdr),
            &format!("{}.base", nd.hdr),
        );
    }

    fn exit_epilogue(&mut self) {
        self.emit_exit_restores(0);
        self.mark_flush("*");
        let saves = self.fdstsaves.clone();
        for s in saves {
            self.l(s);
        }
        self.termjump = true;
    }

    pub fn epilogue(&mut self, retv: &str) {
        self.exit_epilogue();
        let r = if retv.is_empty() {
            "return;".into()
        } else {
            format!("return {retv};")
        };
        self.l(r);
    }

    pub fn propagate_return(&mut self, rfval: &str) {
        self.exit_epilogue();
        if !rfval.is_empty() {
            self.l(format!("gs_rf = {rfval};"));
        }
        let cret = self.cur_info().expect("curinfo").cret;
        if cret >= 0 {
            let (d, cur) = (self.t(), self.curspec.expect("curspec"));
            let ct = self.ct(self.ast.fnspecs[cur].rets[cret as usize], true);
            self.l(format!("{ct} {d} = {{0}};"));
            self.l(format!("return {d};"));
        } else {
            self.l("return;");
        }
    }

    pub fn gen_from_return(&mut self, r: NodeId) {
        let t = self.ast.nodes[r].target_spec.expect("target_spec");
        let (tid, rets) = (self.fromids[&t], self.ast.fnspecs[t].rets.clone());
        self.ensure_from_channels(t);
        let vals = match &self.ast.nodes[r].kind {
            NodeKind::Return { vals, .. } => vals.clone(),
            _ => unreachable!(),
        };
        for (i, &rt) in rets.iter().enumerate() {
            if self.is_bytes_t(rt) {
                let top = self.top(&format!("gs_fdst_{tid}_{i}"));
                self.l(format!("gs_fval_{tid}_{i} = {top};"));
            }
        }
        if vals.len() == rets.len() {
            for (i, &rt) in rets.iter().enumerate() {
                let (val, fdst, lret) = (
                    vals[i],
                    format!("gs_fdst_{tid}_{i}"),
                    format!("gs_lret_{tid}_{i}"),
                );
                if self.is_resz(rt) || self.is_bytes_t(rt) {
                    let lenlv = if self.is_resz(rt) { &lret } else { "" };
                    self.gen_construct(val, &fdst, Some(rt), lenlv);
                } else {
                    let dst = if self.needs_result_location(rt) {
                        format!("(*{lret})")
                    } else {
                        lret
                    };
                    self.gen_any(val, Dst::lvalue(dst, Some(rt)));
                }
            }
        } else {
            let mut chans = Vec::with_capacity(rets.len());
            for (i, &rt) in rets.iter().enumerate() {
                let (stk, lret) = (format!("gs_fdst_{tid}_{i}"), format!("gs_lret_{tid}_{i}"));
                let lret_loc = if self.needs_result_location(rt) {
                    format!("(*{lret})")
                } else {
                    lret.clone()
                };
                if self.is_resz(rt) {
                    chans.push(Dst::stack(stk, Some(rt), lret_loc));
                } else if self.is_bytes_t(rt) {
                    chans.push(Dst::stack(stk, None, ""));
                } else {
                    chans.push(Dst::lvalue(lret_loc, Some(rt)));
                }
            }
            let fixed = self.gen_forward(vals[0], &rets, &chans);
            for (i, f) in fixed.iter().enumerate() {
                if !f.is_empty() && f != &chans[i].s {
                    self.l(format!("{} = {f};", chans[i].s));
                }
            }
        }
        assert!(self.cur_info().expect("curinfo").hasrf);
        self.propagate_return(&tid.to_string());
    }
}
