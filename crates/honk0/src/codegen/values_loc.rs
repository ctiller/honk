use crate::ast::*;
use crate::codegen::CodeGen;
use crate::codegen::state::*;
use crate::token::{ArrayKind, IntStorage};

impl<'a> CodeGen<'a> {
    pub fn pref_var(&self, vd: VarDefId) -> bool {
        let v = &self.ast.vardefs[vd];
        v.ty.is_some_and(|ty| {
            self.ast.types[ty].carries_pool(&self.ast.types) && v.ref_prov.reusable != 0
        })
    }

    pub fn needs_deref(&self, have: Option<TypeId>, want: Option<TypeId>) -> bool {
        match (have, want) {
            (Some(h), Some(w)) => {
                let ht = &self.ast.types[h];
                let wt = &self.ast.types[w];
                ht.is_plain_ref() && !matches!(wt.kind, TypeKind::Ref { .. } | TypeKind::Void)
            }
            _ => false,
        }
    }

    pub fn fat_ref_loc(&mut self, x: &str, sub: TypeId) -> Loc {
        let stk = format!("{x}.stk");
        if self.is_frame_obj(sub) {
            let ct_sub = self.ct(sub, true);
            let s = format!("(*({ct_sub} *){x}.hdr)");
            Loc {
                t: Some(sub),
                val: true,
                stk,
                hdr: s.clone(),
                s,
                ..Default::default()
            }
        } else {
            Loc {
                t: Some(sub),
                stk,
                s: format!("{x}.hdr->base"),
                lenlv: format!("{x}.hdr->len"),
                hdr: format!("(*{x}.hdr)"),
                ..Default::default()
            }
        }
    }

    pub fn bytes_loc(&mut self, ptr: &str, t: TypeId, from: &Loc) -> Loc {
        let is_ref = matches!(self.ast.types[t].kind, TypeKind::Ref { .. });
        let (val, s) = if self.is_fix(t) {
            (true, format!("(*({} *)({ptr}))", self.ct(t, true)))
        } else {
            (false, ptr.to_string())
        };
        Loc {
            t: Some(t),
            val,
            s,
            stk: from.stk.clone(),
            lenlv: from.lenlv.clone(),
            fl: from.fl.clone(),
            flstk: from.flstk.clone(),
            viaref: from.viaref || is_ref,
            ..Default::default()
        }
    }

    pub fn rel_parts(&self, lv: &Loc) -> (String, String) {
        let tid = lv.t.expect("rel_parts expects type on Loc");
        let (len_storage, pool) = match &self.ast.types[tid].kind {
            TypeKind::Ref {
                len_storage, pool, ..
            } => (*len_storage, pool.is_some()),
            _ => panic!("rel_parts on non-ref type"),
        };
        if len_storage == Some(IntStorage::Varint) {
            assert!(!lv.val);
            let f = if pool {
                "gs_uleb_read("
            } else {
                "gs_zig_read("
            };
            (lv.s.clone(), format!("{f}{})", lv.s))
        } else {
            let rct = self.rel_ct(tid);
            let off = if lv.val {
                format!("(int64_t)({rct}){}", lv.s)
            } else {
                format!("(int64_t)*({rct} *)({})", lv.s)
            };
            let faddr = if lv.val {
                format!("((uint8_t *)&{})", lv.s)
            } else {
                lv.s.clone()
            };
            (faddr, off)
        }
    }

    pub fn rel_origin(&mut self, rt: TypeId, faddr: &str) -> String {
        let pool = match &self.ast.types[rt].kind {
            TypeKind::Ref { pool, .. } => *pool,
            _ => None,
        };
        pool.map_or_else(
            || faddr.to_string(),
            |p| format!("({} - 1)", self.pool_base(p)),
        )
    }

    pub fn pointee_lv(&mut self, p: &str, t: TypeId) -> String {
        self.ct(t, true);
        format!("(*{p})")
    }

    pub fn deref_loc(&mut self, lv: &mut Loc) {
        let tid = lv.t.expect("deref_loc on untyped Loc");
        let (sub, len_storage) = match &self.ast.types[tid].kind {
            TypeKind::Ref {
                sub, len_storage, ..
            } => (*sub, *len_storage),
            _ => panic!("deref_loc on non-ref type"),
        };
        if lv.aliasof.is_some() || lv.aliaspath.is_some() {
            let mut nl = match lv.aliaspath {
                Some(ap) => self.gen_loc(ap),
                None => self.var_loc(lv.aliasof.unwrap()),
            };
            if !lv.hbase.is_empty() && !self.is_frame_obj(nl.t.unwrap_or(0)) {
                nl.s = lv.hbase.clone();
            }
            if !lv.hlen.is_empty() {
                nl.hlen = lv.hlen.clone();
            }
            *lv = nl;
            return;
        }
        if len_storage.is_some() {
            let (faddr, off) = self.rel_parts(lv);
            let p = self.t();
            let org = self.rel_origin(tid, &faddr);
            self.l(format!("uint8_t *{p} = {org} + {off};"));
            *lv = self.bytes_loc(&p, sub, lv);
            return;
        }
        let rv = lv.s.clone();
        if self.is_resz(sub) && self.is_frame_obj(sub) {
            let mut nl = self.fat_ref_loc(&rv, sub);
            nl.viaref = lv.viaref;
            *lv = nl;
            return;
        }
        if self.is_resz(sub) {
            *lv = Loc {
                t: Some(sub),
                hdr: format!("(*{rv}.hdr)"),
                s: if lv.hbase.is_empty() {
                    format!("{rv}.hdr->base")
                } else {
                    lv.hbase.clone()
                },
                lenlv: format!("{rv}.hdr->len"),
                lenroot: lv.lenroot.clone(),
                hlen: lv.hlen.clone(),
                viaref: lv.viaref,
                stk: format!("{rv}.stk"),
                fl: if lv.ispref {
                    format!("(*{rv}.fl)")
                } else {
                    lv.fl.clone()
                },
                flstk: if lv.ispref {
                    format!("{rv}.flstk")
                } else {
                    lv.flstk.clone()
                },
                ..Default::default()
            };
            return;
        }
        if self.is_bytes_t(sub) {
            *lv = Loc {
                t: Some(sub),
                s: rv,
                hlen: lv.hlen.clone(),
                viaref: lv.viaref,
                ..Default::default()
            };
            return;
        }
        let desc = if self.is_root(sub) {
            Self::named_root_desc(&rv)
        } else {
            String::new()
        };
        *lv = Loc {
            t: Some(sub),
            val: true,
            s: if !desc.is_empty() {
                desc
            } else {
                self.pointee_lv(&rv, sub)
            },
            hlen: lv.hlen.clone(),
            viaref: lv.viaref,
            ..Default::default()
        };
    }

    pub fn pin_loc(&mut self, lv: &mut Loc) {
        let t = lv.t.expect("pin_loc on untyped Loc");
        let p = self.t();
        if lv.val {
            let ct_t = self.ct(t, true);
            self.l(format!("{ct_t} *{p} = &({});", lv.s));
            lv.s = format!("(*{p})");
        } else if !self.is_resz(t) {
            self.l(format!("uint8_t *{p} = {};", lv.s));
            lv.s = p;
        } else {
            assert!(!lv.hdr.is_empty());
            self.l(format!("gs_rhdr *{p} = &({});", lv.hdr));
            lv.hdr = format!("(*{p})");
            lv.s = format!("{p}->base");
            lv.lenlv = format!("{p}->len");
        }
        if !lv.stk.is_empty() && !self.cacheable_stk(&lv.stk) {
            let s = self.t();
            self.l(format!("gs_stack *{s} = {};", lv.stk));
            lv.stk = s;
        }
        lv.viaref = false;
    }

    pub fn var_loc(&mut self, vd: VarDefId) -> Loc {
        let ty = self.ast.vardefs[vd].ty;
        let mut l = Loc {
            t: ty,
            ..Default::default()
        };
        if let Some(t) = ty
            && self.is_root(t)
            && !self.fvptr.contains(&vd)
        {
            l.rootowner = Some(vd);
        }
        if let Some(&tg) = self.refalias.get(&vd) {
            if let Some(&pit) = self.aliaspath.get(&vd) {
                let tl = self.gen_loc(pit);
                l.val = true;
                l.s = format!("((gs_rref){{ (gs_rhdr *)&{}, {} }})", tl.hdr, tl.stk);
                l.aliaspath = Some(pit);
            } else {
                let tg_ty = self.ast.vardefs[tg].ty;
                let is_ref = matches!(
                    tg_ty.map(|t| &self.ast.types[t].kind),
                    Some(TypeKind::Ref { .. })
                );
                if is_ref {
                    l = self.var_loc(tg);
                } else if tg_ty.is_some_and(|t| self.is_root(t)) {
                    l.val = true;
                    l.s = format!("(&{})", self.var_loc(tg).s);
                    l.aliasof = Some(tg);
                } else {
                    let (hdr, stk) = (self.hdr_lv(tg), self.v_stk_of(tg));
                    l.val = true;
                    l.s = format!("((gs_rref){{ (gs_rhdr *)&{hdr}, {stk} }})");
                    l.aliasof = Some(tg);
                }
            }
            l.t = ty;
            if let Some((b, len)) = self.views.get(&vd) {
                l.hbase = b.clone();
                l.hlen = len.clone();
            }
            return l;
        }
        let name = self.v_name(vd);
        if let Some((b, len)) = self.views.get(&vd) {
            l.hbase = b.clone();
            l.hlen = len.clone();
        }
        let p = self
            .vpool
            .get(&vd)
            .cloned()
            .or_else(|| self.gpools.get(&vd).cloned());
        if let Some(p) = p {
            let hdr = if self.fvptr.contains(&vd) {
                format!("(*{name})")
            } else {
                name
            };
            l.hdr = hdr.clone();
            l.s = self.pool_base_or(Some(vd), &format!("{hdr}.base"));
            l.lenlv = format!("{hdr}.len");
            l.stk = self.v_stk_of(vd);
            l.fl = p.0;
            l.flstk = p.1;
            return l;
        } else if self.ast.vardefs[vd].reusable != 0 {
            l.hdr = format!("(*{name}.hdr)");
            l.s = format!("{name}.hdr->base");
            l.lenlv = format!("{name}.hdr->len");
            l.stk = format!("{name}.stk");
            l.fl = format!("(*{name}.fl)");
            l.flstk = format!("{name}.flstk");
            return l;
        }
        let ty_val = ty.unwrap_or(0);
        if self.is_resz(ty_val) {
            let hdr = if self.fvptr.contains(&vd) {
                format!("(*{name})")
            } else {
                name
            };
            l.hdr = hdr.clone();
            l.stk = self.v_stk_of(vd);
            if self.is_frame_obj(ty_val) {
                l.val = true;
                l.s = hdr;
            } else {
                l.s = self.pool_base_or(Some(vd), &format!("{hdr}.base"));
                l.lenlv = format!("{hdr}.len");
            }
            return l;
        }
        if self.is_bytes_t(ty_val) {
            l.s = name;
            l.stk = self.v_stk_of(vd);
            return l;
        }
        l.val = true;
        l.s = if self.splitroots.contains(&vd) {
            format!("(&{name})")
        } else if self.fvptr.contains(&vd) {
            format!("(*{name})")
        } else {
            name
        };
        let is_var = self.ast.vardefs[vd].is_var;
        let is_ref = matches!(self.ast.types[ty_val].kind, TypeKind::Ref { .. });
        l.viaref = is_var && is_ref;
        if self.pref_var(vd) {
            l.ispref = true;
            l.fl = format!("(*{}.fl)", l.s);
            l.flstk = format!("{}.flstk", l.s);
        }
        l
    }

    pub fn hdr_lv(&mut self, vd: VarDefId) -> String {
        let name = self.v_name(vd);
        if self.fvptr.contains(&vd) {
            format!("(*{name})")
        } else {
            name
        }
    }

    pub fn var_ct(&mut self, vd: VarDefId) -> String {
        if self.pref_var(vd) {
            self.emit_core_types();
            "gs_pref".to_string()
        } else {
            let ty = self.ast.vardefs[vd].ty.expect("var_ct on untyped vardef");
            self.ct(ty, true)
        }
    }

    pub fn v_stk_of(&self, vd: VarDefId) -> String {
        if let Some(s) = self.vstk.get(&vd) {
            return s.clone();
        }
        if let Some(s) = self.gstks.get(&vd) {
            return s.clone();
        }
        String::new()
    }

    pub fn field_ptr(
        &mut self,
        base: &str,
        fields: &[Field],
        ftypes: &[Option<TypeId>],
        fieldidx: usize,
    ) -> String {
        let mut off: i64 = 0;
        let mut cur = String::new();
        for i in 0..fieldidx {
            let f = &fields[i];
            if f.is_pad {
                if f.pad_size > 0 {
                    off += f.pad_size;
                }
                continue;
            }
            let ft = ftypes[i].expect("field type missing in field_ptr");
            if self.is_fix(ft) {
                off += self.fixed_size(ft);
                continue;
            }
            if cur.is_empty() {
                cur = self.t();
                self.l(format!("uint8_t *{cur} = {base} + {off};"));
            } else if off != 0 {
                self.l(format!("{cur} += {off};"));
            }
            off = 0;
            let sz = self.size_x(ft, &cur);
            self.l(format!("{cur} += {sz};"));
        }
        let p = if cur.is_empty() { base } else { &cur };
        if off != 0 {
            format!("({p} + {off})")
        } else {
            p.to_string()
        }
    }

    pub fn array_view(&mut self, lv: &Loc) -> ArrView {
        let mut v = self.raw_array_view(lv);
        if !lv.hlen.is_empty() {
            v.len = lv.hlen.clone();
        }
        v
    }

    pub fn raw_array_view(&mut self, lv: &Loc) -> ArrView {
        let t = lv.t.expect("raw_array_view on untyped Loc");
        let (elems, len, lenlv, elem, typedelems) = match &self.ast.types[t].kind {
            TypeKind::Slice { sub } => (
                format!("{}.data", lv.s),
                format!("{}.len", lv.s),
                String::new(),
                *sub,
                !self.is_bytes_t(*sub),
            ),
            TypeKind::Array {
                akind, sub, size, ..
            } => {
                let elem = *sub;
                match akind {
                    ArrayKind::Fixed => {
                        assert!(lv.val);
                        (
                            format!("{}.e", lv.s),
                            size.to_string(),
                            String::new(),
                            elem,
                            true,
                        )
                    }
                    ArrayKind::Limited => {
                        if lv.val {
                            (
                                format!("{}.e", lv.s),
                                format!("(int64_t){}.len", lv.s),
                                format!("{}.len", lv.s),
                                elem,
                                true,
                            )
                        } else {
                            (
                                format!("(({}) + 8)", lv.s),
                                format!("(int64_t)*(gs_u32 *)(({}) + 4)", lv.s),
                                format!("(*(gs_u32 *)(({}) + 4))", lv.s),
                                elem,
                                false,
                            )
                        }
                    }
                    ArrayKind::Var => {
                        assert!(!lv.val);
                        let ls = self.len_store(t);
                        if ls == IntStorage::Varint {
                            let p = self.t();
                            self.l(format!(
                                "uint8_t *{p} = ({}) + GS_ULEB_SIZE({});",
                                lv.s, lv.s
                            ));
                            (
                                p,
                                format!("GS_ULEB_READ({})", lv.s),
                                String::new(),
                                elem,
                                false,
                            )
                        } else {
                            let (isz, ict) = (Self::int_size(ls), Self::int_ct(ls, true));
                            (
                                format!("(({}) + {isz})", lv.s),
                                format!("(int64_t)*({ict} *)({})", lv.s),
                                String::new(),
                                elem,
                                false,
                            )
                        }
                    }
                    _ => {
                        assert!(!lv.val && !lv.lenlv.is_empty());
                        (
                            format!("({})", lv.s),
                            format!("({})", lv.lenlv),
                            lv.lenlv.clone(),
                            elem,
                            false,
                        )
                    }
                }
            }
            _ => panic!("raw_array_view on non-array, non-slice"),
        };
        ArrView {
            elems,
            len,
            lenlv,
            elem: Some(elem),
            typedelems,
        }
    }

    pub fn add_view(&mut self, vd: VarDefId) -> bool {
        if self.views.contains_key(&vd) {
            return false;
        }
        let Some(t) = self.ast.vardefs[vd].ty else {
            return false;
        };
        let (sub, optional, len_storage) = match &self.ast.types[t].kind {
            TypeKind::Ref {
                sub,
                optional,
                len_storage,
                ..
            } => (*sub, *optional, *len_storage),
            _ => return false,
        };
        if optional || len_storage.is_some() {
            return false;
        }
        let akind = match &self.ast.types[sub].kind {
            TypeKind::Array { akind, .. } => *akind,
            _ => return false,
        };
        if akind == ArrayKind::Fixed
            || (akind == ArrayKind::Var && self.len_store(sub) == IntStorage::Varint)
        {
            return false;
        }
        if !self.vnames.contains_key(&vd)
            && !self.gnames.contains_key(&vd)
            && !self.aliasbound.contains(&vd)
        {
            return false;
        }
        let mut lv = self.var_loc(vd);
        self.deref_loc(&mut lv);
        let v = self.array_view(&lv);
        let mut nb = String::new();
        if self.is_resz(sub) {
            nb = self.t();
            self.l(format!("uint8_t *{nb} = {};", v.elems));
        }
        let nl = self.t();
        self.l(format!("int64_t {nl} = {};", v.len));
        self.views.insert(vd, (nb, nl));
        true
    }

    pub fn field_root(&self, mut vd: VarDefId) -> VarDefId {
        for _ in 0..16 {
            if self.aliaspath.contains_key(&vd) {
                break;
            }
            if let Some(&tgt) = self.refalias.get(&vd) {
                vd = tgt;
            } else {
                break;
            }
        }
        vd
    }

    pub fn add_field_view(&mut self, fp: &FieldPath) -> bool {
        let vd = self.field_root(fp.0);
        let key = (vd, fp.1.clone());
        if self.fieldviews.contains_key(&key) || fp.1.is_empty() {
            return false;
        }
        let Some(t) = self.ast.vardefs[vd].ty else {
            return false;
        };
        if let TypeKind::Ref {
            optional,
            len_storage,
            ..
        } = self.ast.types[t].kind
            && (optional || len_storage.is_some())
        {
            return false;
        }
        if !self.vnames.contains_key(&vd)
            && !self.gnames.contains_key(&vd)
            && !self.aliasbound.contains(&vd)
        {
            return false;
        }
        let mut lv = self.var_loc(vd);
        if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
            self.deref_loc(&mut lv);
        }
        for &f in &fp.1 {
            let lvt = lv.t.unwrap_or(0);
            if !matches!(self.ast.types[lvt].kind, TypeKind::Struct { .. }) || !lv.val {
                return false;
            }
            lv = self.field_loc_at(lv, f);
        }
        let lvt = lv.t.unwrap_or(0);
        if !matches!(self.ast.types[lvt].kind, TypeKind::Array { .. })
            || !self.is_resz(lvt)
            || self.is_frame_obj(lvt)
            || lv.lenlv.is_empty()
        {
            return false;
        }
        let v = self.raw_array_view(&lv);
        let (nb, nl) = (self.t(), self.t());
        self.l(format!("uint8_t *{nb} = {};", v.elems));
        self.l(format!("int64_t {nl} = {};", v.len));
        self.fieldviews.insert(key, (nb, nl));
        true
    }

    pub fn use_field_view(&self, d: NodeId, lv: &mut Loc) {
        let lvt = lv.t.unwrap_or(0);
        if lv.lenlv.is_empty()
            || !matches!(self.ast.types[lvt].kind, TypeKind::Array { .. })
            || !self.is_resz(lvt)
            || self.is_frame_obj(lvt)
        {
            return;
        }
        let mut path = Vec::new();
        let mut cur = d;
        loop {
            let node = &self.ast.nodes[cur];
            let NodeKind::Dot { obj, .. } = node.kind else {
                break;
            };
            if !node.is_field() {
                return;
            }
            path.push(node.field_idx as usize);
            cur = obj;
        }
        let id_node = &self.ast.nodes[cur];
        let Some(vdef) = id_node.vdef else { return };
        if !matches!(id_node.kind, NodeKind::Ident { .. }) {
            return;
        }
        path.reverse();
        let key = (self.field_root(vdef), path);
        if let Some((b, l)) = self.fieldviews.get(&key) {
            lv.s = b.clone();
            lv.hlen = l.clone();
        }
    }

    pub fn fixed_local(&mut self, t: TypeId, name: &mut String, init: &str, forlocal: bool) {
        let ct = self.ct(t, true);
        if !self.large_fixed_on_stack(t) {
            if init.is_empty() {
                self.l(format!("{ct} {name};"));
            } else {
                self.l(format!("{ct} {name} = {init};"));
            }
            return;
        }
        let stk = self.alloc_stk(forlocal);
        let top = self.top(&stk);
        self.l(format!("{ct} *{name} = ({ct} *){top};"));
        self.save_base(forlocal, &stk, &format!("(uint8_t *){name}"));
        self.bump(&stk, &format!("sizeof({ct})"));
        *name = format!("(*{name})");
        if init == "{0}" {
            self.l(format!("GS_MEMZERO(&{name}, sizeof({name}));"));
        } else if !init.is_empty() {
            self.l(format!("{name} = {init};"));
        }
    }

    pub fn snapshot(&mut self, t: TypeId, x: &str) -> String {
        let mut tname = self.t();
        self.fixed_local(t, &mut tname, x, false);
        tname
    }

    pub fn gen_pure(&mut self, n: NodeId) -> String {
        if matches!(
            self.ast.nodes[n].kind,
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } | NodeKind::BoolLit(_)
        ) {
            return self.gen_x(n);
        }
        let et = self.ast.nodes[n]
            .expr_type
            .expect("gen_pure on untyped node");
        let x = self.gen_x(n);
        self.snapshot(et, &x)
    }
}
