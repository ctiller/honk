use super::state::*;
use crate::ast::*;
use crate::builtins::*;
use crate::token::{ArrayKind, IntStorage};

impl<'a> TypeCheck<'a> {
    pub(crate) fn check_builtin_member(
        &mut self,
        c: NodeId,
        d: &'static BuiltinDef,
        args: &mut [NodeId],
        precv: Option<&mut Val>,
    ) -> Val {
        let c_line = self.ast.nodes[c].line;
        let mut rv = Val::default();
        let mut elem = 0;
        let mut recvarr = None;
        let mut ak = ArrayKind::Fixed;
        if (d.flags & BF_MEMBER) != 0 {
            if let Some(pr) = precv {
                rv = pr.clone();
            } else {
                rv = self.check_v(args[0], None);
                self.ast.nodes[args[0]].expr_type = rv.ty;
            }
            self.no_untyped_empty_array(&rv, args[0], d.name);
            let mut rt = rv.ty.unwrap();
            if self.ast.types[rt].is_plain_ref()
                && let TypeKind::Ref { sub, .. } = self.ast.types[rt].kind
            {
                rt = sub;
                if matches!(self.ast.types[rt].kind, TypeKind::Slice { .. }) {
                    let mut sv = self.slot_view(&rv, rt);
                    sv.reached = None;
                    rv.prov = sv;
                } else {
                    rv.clear_reads();
                    rv.reached = Some(self.load_type(rt));
                }
            }
            if let TypeKind::Array { akind, sub, .. } = self.ast.types[rt].kind {
                ak = akind;
                elem = sub;
                recvarr = Some(rt);
            } else if let TypeKind::Slice { sub } = self.ast.types[rt].kind {
                elem = sub;
            }
            if (recv_kind_of(&self.ast.types[rt]) & d.recv) == 0 {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(c, format!(".{} is not available on {ts}", d.name));
            }
            if (d.flags & BF_WRITE) != 0 && !rv.writable {
                self.error(c, format!("cannot .{} through a non-writable value (let, const, or a read-only instantiation, §9.5)", d.name));
            }
            let not_pool_ref = |tc: &Self, ru: i32| -> String {
                if (rv.reusable & ru) != 0 {
                    return String::new();
                }
                for a in &rv.prov.roots.alts {
                    if let Some(r) = a.root
                        && (tc.ast.vardefs[r].reusable & ru) != 0
                    {
                        return format!(
                            ": {} may point at {}, but is not a pool reference",
                            tc.expr_str(args[0]),
                            tc.ast.vardefs[r].name
                        );
                    }
                }
                String::new()
            };
            if (d.flags & BF_REUSABLE) != 0 && (rv.reusable & RU_SLOTS) == 0 {
                let extra = if rv.reusable != 0 {
                    ", not on the slice pools of reusable[]"
                } else {
                    ""
                };
                let notpool = not_pool_ref(self, RU_SLOTS);
                self.error(
                    c,
                    format!(
                        ".{} exists on reusable pools only{extra}{notpool} (§5.4)",
                        d.name
                    ),
                );
            }
            if (d.flags & BF_SLICEPOOL) != 0 && (rv.reusable & RU_SLICES) == 0 {
                let extra = if rv.reusable != 0 {
                    ", not on the slot pools of reusable"
                } else {
                    ""
                };
                let notpool = not_pool_ref(self, RU_SLICES);
                self.error(
                    c,
                    format!(
                        ".{} exists on reusable[] pools only{extra}{notpool} (§5.4)",
                        d.name
                    ),
                );
            }
        }

        if d.kind == BuiltinKind::MoveFrom {
            if self.class_of(elem) != SizeClass::Fixed {
                self.error(c, ".move_from requires fixed-size elements");
            }
            let sv = self.check_v(args[1], None);
            self.ast.nodes[args[1]].expr_type = sv.ty;
            let sv_ty = sv.ty.unwrap();
            if !matches!(self.ast.types[sv_ty].kind, TypeKind::Slice { .. })
                || !self.type_eq(self.ast.types[sv_ty].slice_sub().unwrap(), elem)
            {
                let es = self.type_str(elem);
                let ss = self.type_str(sv_ty);
                self.error(c, format!(".move_from takes a slice of {es}, got {ss}"));
            }
            if self.has_rel_ref_t(elem, false) {
                self.error(
                    c,
                    ".move_from cannot copy elements containing self-relative references",
                );
            }
            self.appended_copies(args[1], &sv, elem, &rv);
            return self.void_val();
        }

        if elem != 0 && matches!(self.ast.types[elem].kind, TypeKind::Void) {
            let mut rt = rv.ty.unwrap();
            if self.ast.types[rt].is_plain_ref()
                && let TypeKind::Ref { sub, .. } = self.ast.types[rt].kind
            {
                rt = sub;
            }
            if d.args.starts_with('e') {
                let av_raw = self.check_v(args[1], None);
                let av = self.decay_ref(&av_raw);
                self.judge_cast_at(args[1], None, &av);
                let pending = self.pending_elem_from(&av, args[1]);
                self.complete_pending(rt, pending, c_line);
            } else if d.args.starts_with('a') {
                let av_raw = self.check_v(args[1], None);
                let av = self.decay_ref(&av_raw);
                let pending = self.pending_elem_from_seq(&av, c);
                self.complete_pending(rt, pending, c_line);
            } else if d.kind == BuiltinKind::Format {
                let u8_t = self.ast.int_types[IntStorage::U8 as usize];
                self.complete_pending(rt, u8_t, c_line);
            } else {
                self.require_complete(rt, c_line);
            }
            if let TypeKind::Array { sub, .. } = self.ast.types[rt].kind {
                elem = sub;
            }
        }

        if !d.grows.is_empty() && (d.flags & BF_OUTARG) == 0 {
            let grows_str = format!("{} {}", d.grows, self.expr_str(args[0]));
            self.note_grow(c, &rv, &grows_str, recvarr);
        }

        if d.kind == BuiltinKind::ToBytes || d.kind == BuiltinKind::BytesOf {
            let mut why = String::new();
            if !self.image_safe(elem, &mut why) {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(c, format!("{} cannot write {ts} out: {why}", d.name));
            }
            if d.kind == BuiltinKind::BytesOf {
                self.no_temporary_literal(args[0], rv.ty.unwrap());
                let mut v = Val {
                    ty: Some(self.cu8slice),
                    ..Default::default()
                };
                v.prov = rv.prov.clone();
                v.writable = false;
                v.reusable = 0;
                v.byte_view = true;
                v.fresh_view = true;
                self.push_builtin_ret(c, v.ty.unwrap());
                return v;
            }
            if args.len() == 2 {
                self.check_byte_out(c, args[1], "to_bytes(a, out)");
                return self.void_val();
            }
            let t = self.grow_u8_array(c_line);
            self.push_builtin_ret(c, t);
            let mut v = Val {
                ty: Some(t),
                ..Default::default()
            };
            let tr = self.temp_root();
            v.set(Some(tr), false, None, false);
            return v;
        }

        if d.kind == BuiltinKind::Format {
            if !self.is_u8(elem) {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(c, format!(".format appends text to u8 arrays, not {ts}"));
            }
            for i in 1..args.len() {
                self.check_printable(c, d.name, args, i, Some(&rv));
            }
            return self.void_val();
        }

        let shrink = (d.flags & BF_SHRINKS) != 0;
        if matches!(d.kind, BuiltinKind::Push | BuiltinKind::Append)
            || (d.kind == BuiltinKind::Resize && args.len() == 3)
        {
            self.check_grow_right(args[0]);
        }
        if shrink
            && matches!(ak, ArrayKind::Grow | ArrayKind::GrowShrink)
            && matches!(
                d.kind,
                BuiltinKind::Pop | BuiltinKind::PopN | BuiltinKind::Clear
            )
        {
            self.check_shrink_right(c, args[0]);
            let op = if d.kind == BuiltinKind::Clear {
                "clear"
            } else {
                "pop"
            };
            self.check_whole_borrows(c, args[0], op);
        }
        // `resize(n)` shrinks unless it goes back to a length a grow-shrink
        // array recorded (§5.2).
        if d.kind == BuiltinKind::Resize
            && args.len() == 2
            && matches!(ak, ArrayKind::Grow | ArrayKind::GrowShrink)
            && !(ak == ArrayKind::GrowShrink && self.resizes_to_mark(c, args[0], args[1]))
        {
            self.check_shrink_right(c, args[0]);
        }
        if ak == ArrayKind::Grow && shrink {
            self.check_grow_shrink(c, d.name, args[0], &rv);
            if d.kind != BuiltinKind::Clear && self.class_of(elem) != SizeClass::Fixed {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(
                    c,
                    format!(
                        ".{} needs fixed-size elements: {ts} is sequential (§3.3)",
                        d.name
                    ),
                );
            }
        }
        if ak == ArrayKind::GrowShrink && shrink {
            let unref_t = if self.ast.types[rv.ty.unwrap()].is_plain_ref() {
                match self.ast.types[rv.ty.unwrap()].kind {
                    TypeKind::Ref { sub, .. } => sub,
                    _ => rv.ty.unwrap(),
                }
            } else {
                rv.ty.unwrap()
            };
            let bal = if d.kind == BuiltinKind::Resize && self.resizes_to_mark(c, args[0], args[1])
            {
                ShrinkBalance::Balanced
            } else {
                ShrinkBalance::Unbalanced
            };
            let expr = self.expr_str(args[0]);
            self.shrink_through(c, d.name, &expr, &rv.prov.roots, unref_t, bal);
        }

        if d.kind == BuiltinKind::Resize {
            self.check_int_any(args[1]);
            if args.len() == 3 {
                self.elem_arg(&mut args[2], elem, &mut rv, true);
                if self.has_rel_ref_t(elem, false)
                    && matches!(
                        self.ast.nodes[args[2]].kind,
                        NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. }
                    )
                {
                    let ts = self.type_str(elem);
                    self.error(args[2], format!(".resize copies its fill value into every slot it adds: copying a value of type {ts}, which contains self-relative references, is not supported; push the elements, which constructs each in place"));
                }
            }
            return self.void_val();
        }

        if d.kind == BuiltinKind::IndexOf {
            if self.class_of(elem) != SizeClass::Fixed {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(
                    c,
                    format!(".index_of needs fixed-size elements: {ts} is sequential (§3.3)"),
                );
            }
            let mut av = self.check_v(args[1], None);
            let av_ty = av.ty.unwrap();
            if av.lvalue
                && !matches!(self.ast.types[av_ty].kind, TypeKind::Ref { .. })
                && self
                    .storage_type(&av)
                    .is_some_and(|st| self.type_eq(st, elem))
            {
                args[1] = self.auto_ref(args[1], &mut av, false);
            } else if self.user_ref_of(args[1]) {
                let ch = match &self.ast.nodes[args[1]].kind {
                    NodeKind::Unary { expr, .. } => *expr,
                    _ => args[1],
                };
                let es = self.expr_str(ch);
                self.warn(
                    args[1],
                    format!("redundant &: {es} is passed by reference without it (§4.1)"),
                );
            }
            self.ast.nodes[args[1]].expr_type = av.ty;
            let av_ty = av.ty.unwrap();
            if !self.ast.types[av_ty].is_plain_ref()
                || !self.type_eq(self.ast.types[av_ty].ref_sub().unwrap(), elem)
            {
                let rvs = self.type_str(rv.ty.unwrap());
                let st = self.type_str(self.storage_type(&av).unwrap_or(av_ty));
                self.error(
                    c,
                    format!(".index_of takes a reference to an element of {rvs}, got {st}"),
                );
            }
            self.check_rooted_at_receiver(c, d.name, (&rv, &av), elem, ("a reference", "§3.3"));
        }

        if d.kind == BuiltinKind::RangeIndex || d.kind == BuiltinKind::CheckLength {
            if self.class_of(elem) != SizeClass::Fixed {
                let ts = self.type_str(rv.ty.unwrap());
                self.error(
                    c,
                    format!(
                        ".{} needs fixed-size elements: {ts} is sequential (§3.3)",
                        d.name
                    ),
                );
            }
            if d.kind == BuiltinKind::RangeIndex {
                let sv = self.check_v(args[1], None);
                self.ast.nodes[args[1]].expr_type = sv.ty;
                let sv_ty = sv.ty.unwrap();
                if !matches!(self.ast.types[sv_ty].kind, TypeKind::Slice { .. })
                    || !self.type_eq(self.ast.types[sv_ty].slice_sub().unwrap(), elem)
                {
                    let ts = self.type_str(rv.ty.unwrap());
                    let st = self.type_str(sv_ty);
                    self.error(c, format!(".range_index takes a slice of {ts}, got {st}"));
                }
                self.ast.nodes[c]
                    .call_info
                    .get_or_insert_with(Box::default)
                    .pool_check = !self.rooted_at_receiver(&rv, &sv, elem);
            }
            if args.len() == 3 {
                self.check_arg(&mut args[2], Some(self.u8slice));
                if !matches!(self.ast.nodes[args[2]].kind, NodeKind::StrLit { .. }) {
                    self.error(
                        args[2],
                        format!(".{} takes its abort message as a string literal", d.name),
                    );
                }
            }
        }

        if d.kind == BuiltinKind::AllocSlice
            || d.kind == BuiltinKind::ReallocSlice
            || d.kind == BuiltinKind::FreeSlice
        {
            if d.kind != BuiltinKind::AllocSlice {
                let sv = self.check_v(args[1], None);
                self.ast.nodes[args[1]].expr_type = sv.ty;
                let sv_ty = sv.ty.unwrap();
                if !matches!(self.ast.types[sv_ty].kind, TypeKind::Slice { .. })
                    || !self.type_eq(self.ast.types[sv_ty].slice_sub().unwrap(), elem)
                {
                    let rvs = self.type_str(rv.ty.unwrap());
                    let st = self.type_str(sv_ty);
                    self.error(c, format!(".{} takes a slice of {rvs}, got {st}", d.name));
                }
                if !self.rooted_at_receiver(&rv, &sv, elem) {
                    let cur_spec = self.cur_real_frame().spec;
                    let own = |tc: &Self, r: Option<VarDefId>| -> bool {
                        r.is_some_and(|vd| {
                            tc.ast.vardefs[vd].is_global
                                || tc.ast.vardefs[vd].owner_spec == cur_spec
                        })
                    };
                    let sv_root = sv.root(&self.ast.vardefs);
                    if sv.exact()
                        && own(self, sv_root)
                        && !rv.none()
                        && !rv.prov.roots.has(sv_root)
                        && rv.prov.roots.all(|a| own(self, a.root))
                        && !self.verdict_deferred()
                    {
                        let rname = sv_root.map_or("", |r| &self.ast.vardefs[r].name);
                        self.error(c, format!(".{} needs a slice of the pool it is called on (§5.4); this one is rooted at {rname}", d.name));
                    }
                    self.ast.nodes[c]
                        .call_info
                        .get_or_insert_with(Box::default)
                        .pool_check = true;
                }
            }
            if d.kind != BuiltinKind::FreeSlice {
                let last_arg = *args.last().unwrap();
                self.check_int_any(last_arg);
                let mut why = String::new();
                if !self.has_default(elem, &mut why) {
                    let es = self.type_str(elem);
                    self.error(c, format!(".{} fills the elements it adds with default values, and {es} has none: {why} (§5.4)", d.name));
                }
                let dinit = self.ast.nodes[c]
                    .call_info
                    .as_ref()
                    .and_then(|ci| ci.default_init);
                let mut dinit = if let Some(init) = dinit {
                    init
                } else {
                    let init = self.default_call(elem, c_line).unwrap();
                    self.ast.nodes[c]
                        .call_info
                        .get_or_insert_with(Box::default)
                        .default_init = Some(init);
                    init
                };
                let logbase = self.cur.growlog.len();
                self.elem_arg(&mut dinit, elem, &mut rv, false);
                self.ast.nodes[c]
                    .call_info
                    .get_or_insert_with(Box::default)
                    .default_init = Some(dinit);
                self.check_grows_since(
                    logbase,
                    &rv,
                    "the default elements allocated in a slice pool",
                    recvarr,
                );
            }
            if d.kind == BuiltinKind::ReallocSlice && self.has_rel_ref_t(elem, false) {
                let es = self.type_str(elem);
                self.error(c, format!(".realloc_slice may move the slice, which a value of type {es} cannot survive: it contains self-relative references (§3.9)"));
            }
        }

        let base = if (d.flags & BF_MEMBER) != 0 { 1 } else { 0 };
        for (i, ch) in d.args.chars().enumerate() {
            let an = &mut args[base + i];
            match ch {
                'i' => {
                    self.check_int_any(*an);
                }
                'e' => {
                    let logbase = self.cur.growlog.len();
                    self.elem_arg(an, elem, &mut rv, false);
                    if self.built_in_place(elem) {
                        let action = if d.kind == BuiltinKind::Push {
                            "pushed into "
                        } else {
                            "allocated in "
                        };
                        let what_str =
                            format!("the element {action}{}", self.receiver_str(args[0], &rv));
                        self.check_grows_since(logbase, &rv, &what_str, recvarr);
                    }
                }
                'a' => {
                    let logbase = self.cur.growlog.len();
                    let is_al = matches!(
                        &self.ast.nodes[*an].kind,
                        NodeKind::ArrayLit { cap_expr: None, .. }
                    );
                    let av = if is_al {
                        let run_t = self.appended_run(elem, *an);
                        let dst = Dest::from_roots(rv.prov.roots.clone(), false, rv.reached);
                        self.check_value_at(an, Some(run_t), dst, false)
                    } else {
                        self.check_v(*an, None)
                    };
                    self.ast.nodes[*an].expr_type = av.ty;
                    let mut t2 = av.ty.unwrap();
                    if self.ast.types[t2].is_plain_ref()
                        && let TypeKind::Ref { sub, .. } = self.ast.types[t2].kind
                    {
                        t2 = sub;
                    }
                    let mut selem = None;
                    if let TypeKind::Array { sub, .. } = self.ast.types[t2].kind {
                        selem = Some(sub);
                    } else if let TypeKind::Slice { sub } = self.ast.types[t2].kind {
                        selem = Some(sub);
                    }
                    if av.strlit {
                        selem = Some(self.ast.int_types[IntStorage::U8 as usize]);
                    }
                    if selem.is_none() || !self.type_eq(selem.unwrap(), elem) {
                        let es = self.type_str(elem);
                        let ts = self.type_str(av.ty.unwrap());
                        self.error(
                            c,
                            format!(".{} takes an array or slice of {es}, got {ts}", d.name),
                        );
                    }
                    if !is_al {
                        self.appended_copies(*an, &av, elem, &rv);
                    }
                    let inplace = if is_al {
                        self.class_of(elem) != SizeClass::Fixed || self.has_rel_ref_t(elem, true)
                    } else {
                        matches!(self.ast.nodes[*an].kind, NodeKind::Call { .. })
                            && ak != ArrayKind::Limited
                            && self.class_of(t2) != SizeClass::Fixed
                    };
                    if inplace {
                        let what_str =
                            format!("the run appended to {}", self.receiver_str(args[0], &rv));
                        self.check_grows_since(logbase, &rv, &what_str, recvarr);
                    }
                }
                _ => unreachable!(),
            }
        }

        let mut v = self.void_val();
        let heldread = |tc: &mut Self, v: &mut Val| {
            let lv = LVal {
                prov: rv.prov.clone(),
                ty: Some(elem),
                fromstorage: true,
                isslot: true,
                ..Default::default()
            };
            let read_v = tc.container_read(lv);
            v.ty = Some(tc.load_type(elem));
            v.prov = read_v.prov;
            tc.push_builtin_ret(c, v.ty.unwrap());
        };
        let ret_ch = d.rets.chars().next().unwrap_or('\0');
        match ret_ch {
            '\0' => {}
            'i' => {
                v.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
            }
            'e' => {
                if self.ast.types[elem].is_ref_or_slice() {
                    heldread(self, &mut v);
                } else {
                    v.ty = Some(self.load_type(elem));
                    v.set(Some(self.temp_root()), false, None, false);
                    if self.holds_plain_ref(v.ty.unwrap()) {
                        v.contents = self.held_at(&rv.prov.roots, false);
                        for a in &mut v.contents.alts {
                            a.slotread = true;
                        }
                        v.holderset = true;
                        v.holderfrom = self.holder_source(&rv.prov.roots);
                        self.mark_class_copy(&mut v);
                    }
                    self.push_builtin_ret(c, v.ty.unwrap());
                }
            }
            'r' => {
                if matches!(self.ast.types[elem].kind, TypeKind::Ref { .. }) {
                    heldread(self, &mut v);
                } else {
                    v.ty = Some(self.ast.ref_to(elem, c_line, false));
                    v.prov.roots.take_alts(&rv.prov.roots);
                    v.prov.roots.clear_reads();
                    v.writable = rv.writable;
                    self.push_builtin_ret(c, v.ty.unwrap());
                }
            }
            's' => {
                v.ty = Some(self.ast.slice_of(elem, c_line));
                v.prov.roots.take_alts(&rv.prov.roots);
                v.prov.roots.clear_reads();
                v.writable = rv.writable;
                self.push_builtin_ret(c, v.ty.unwrap());
            }
            _ => unreachable!(),
        }
        v
    }
}
