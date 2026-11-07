use std::fmt::Write;

use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;
use super::unused::prune_dead_locals;

fn raw_loc(s: String, t: TypeId, val: bool) -> Loc {
    let mut l = Loc::default();
    (l.s, l.t, l.val) = (s, Some(t), val);
    l
}

impl<'a> CodeGen<'a> {
    pub fn grow_u8(&mut self) -> TypeId {
        if let Some(t) = self.growu8 {
            return t;
        }
        let u8_t = self.ast.int_types[IntStorage::U8 as usize];
        let ast = &mut self.ast;
        let t = ast.array_of(u8_t, ArrayKind::Grow, Line::default(), -1);
        self.growu8 = Some(t);
        t
    }

    pub fn temp_builder(&mut self) -> Loc {
        let (mut stk, u8_t) = (String::new(), self.grow_u8());
        let h = self.rz_temp(u8_t, &mut stk);
        self.rz_temp_loc(u8_t, &h, &stk)
    }

    pub fn fmt_context(&self, c: NodeId, arg: NodeId) -> NodeId {
        let ci = match self.ast.nodes[c].call_info.as_ref() {
            Some(ci) if !ci.fmt_contexts.is_empty() => ci,
            _ => return c,
        };
        let s = (ci.builtin == BuiltinKind::Format as i32) as usize;
        let pos = self.ast.arg_nodes(c)[s..].iter().position(|&a| a == arg);
        pos.and_then(|i| ci.fmt_contexts.get(i).copied())
            .unwrap_or(c)
    }

    pub fn fmt_spec_for(&self, c: NodeId, t: TypeId) -> Option<FnSpecId> {
        let ci = self.ast.nodes[c].call_info.as_ref()?;
        ci.fmt_specs
            .iter()
            .find(|&&(ft, _)| self.t_eq(ft, t))
            .map(|&(_, sp)| sp)
    }

    pub fn simple_text(&self, c: NodeId, t: TypeId) -> bool {
        if self.fmt_spec_for(c, t).is_some() {
            return false;
        }
        match self.ast.types[t].kind {
            TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool => true,
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => self.ast.types[sub].is_u8(),
            _ => false,
        }
    }

    pub fn render_lit(&mut self, out: &mut Loc, text: &str) {
        // A type specialized for an instance renders as its declaration
        // does, the instance left out (language §3.7).
        let text = &strip_instance(text);
        let (top, raw, len) = (
            self.top(&out.stk),
            self.str_raw(text.as_bytes()),
            text.len(),
        );
        self.l(format!("GS_MEMCPY({top}, {raw}, {len});"));
        self.bump(&out.stk, &len.to_string());
        self.l(format!("{} += {len};", out.lenlv));
    }

    pub fn render_n(&mut self, out: &mut Loc, nexpr: &str) {
        let n = self.t();
        self.l(format!("int64_t {n} = {nexpr};"));
        self.bump(&out.stk, &n);
        self.l(format!("{} += {n};", out.lenlv));
    }

    fn fmt_prim_expr(k: &TypeKind, dst: &str, v: &str) -> String {
        match k {
            TypeKind::PrimInt(IntStorage::U64) => format!("gs_fmt_u64({dst}, {v})"),
            TypeKind::PrimInt(_) => format!("gs_fmt_i64({dst}, (int64_t)({v}))"),
            TypeKind::PrimFloat { is_f32: true } => format!("gs_fmt_f32({dst}, {v})"),
            TypeKind::PrimFloat { is_f32: false } => format!("gs_fmt_f64({dst}, (double)({v}))"),
            TypeKind::PrimBool => format!("gs_fmt_bool({dst}, {v})"),
            _ => unreachable!(),
        }
    }

    fn rref_of(&mut self, hdr: &str, stk: &str) -> String {
        let r = self.t();
        self.l(format!("gs_rref {r} = {{ (gs_rhdr *)&{hdr}, {stk} }};"));
        r
    }

    fn render_fields(
        &mut self,
        out: &mut Loc,
        lv: Loc,
        f: &[Field],
        ft: &[Option<TypeId>],
        c: NodeId,
        ln: Line,
    ) {
        let mut first = true;
        for (i, _) in f.iter().enumerate().filter(|(_, f)| !f.is_pad) {
            if !std::mem::replace(&mut first, false) {
                self.render_lit(out, ", ");
            }
            let fl = self.field_loc_at(lv.clone(), i);
            self.render_loc(out, fl, ft[i].unwrap(), true, c, ln);
        }
        self.render_lit(out, " }");
    }

    pub fn render_loc(
        &mut self,
        out: &mut Loc,
        mut lv: Loc,
        t: TypeId,
        nested: bool,
        c: NodeId,
        ln: Line,
    ) {
        use TypeKind as TK;
        let is_ref = |ty: TypeId| matches!(self.ast.types[ty].kind, TK::Ref { .. });
        if lv.t.is_some_and(is_ref) && !is_ref(t) {
            self.deref_loc(&mut lv);
        }
        if let Some(sp) = self.fmt_spec_for(c, t) {
            self.emit_user_format(out, lv, sp, ln);
            return;
        }
        let nominal = matches!(
            self.ast.types[t].kind,
            TK::Struct { .. } | TK::Variant { .. } | TK::Enum { .. }
        );
        if nominal {
            if (!self.is_resz(t) || (!lv.hdr.is_empty() && !lv.stk.is_empty()))
                && self.rendering.iter().any(|&r| self.t_eq(r, t))
            {
                self.emit_render_call(out, &lv, t, ln);
                return;
            }
            self.rendering.push(t);
        }
        let has_fmt = self.ast.nodes[c]
            .call_info
            .as_ref()
            .is_some_and(|ci| !ci.fmt_specs.is_empty());
        if lv.viaref && nominal && has_fmt {
            self.pin_loc(&mut lv);
        }

        match self.ast.types[t].kind.clone() {
            ref k @ (TK::PrimInt(_) | TK::PrimFloat { .. } | TK::PrimBool) => {
                let vt = match k {
                    TK::PrimInt(IntStorage::Varint) => self.ast.int_types[IntStorage::I64 as usize],
                    _ => t,
                };
                let x = self.load_loc(lv, vt, ln);
                let expr = Self::fmt_prim_expr(k, &self.top(&out.stk), &x);
                self.render_n(out, &expr);
            }
            TK::Ref { sub, optional, .. } => {
                let lvt = lv.t.expect("Loc t missing");
                if !matches!(self.ast.types[lvt].kind, TK::Ref { .. }) {
                    self.fail(ln, "internal: reference render of a value");
                }
                if optional {
                    let x = self.load_loc(lv.clone(), lvt, ln);
                    let rz = self.is_resz(sub);
                    let chk = if rz { ".hdr == 0" } else { " == NULL" };
                    self.l(format!("if (({x}){chk}) {{"));
                    self.ind += 1;
                    self.render_lit(out, "null");
                    self.ind -= 1;
                    self.l("} else {");
                    self.ind += 1;
                }
                self.deref_loc(&mut lv);
                self.render_loc(out, lv, sub, nested, c, ln);
                if optional {
                    self.ind -= 1;
                    self.l("}");
                }
            }
            TK::Array { sub, .. } | TK::Slice { sub } => {
                let v = self.array_view(&lv);
                if self.ast.types[sub].is_u8() {
                    if nested {
                        let (top, elems, len) = (self.top(&out.stk), &v.elems, &v.len);
                        self.render_n(
                            out,
                            &format!("gs_fmt_quoted({top}, (const uint8_t *)({elems}), {len})"),
                        );
                    } else {
                        let (n, cp, elems, len) = (self.t(), Self::copy_fn(), &v.elems, &v.len);
                        self.l(format!("int64_t {n} = {len};"));
                        let top = self.top(&out.stk);
                        self.l(format!(
                            "{cp}({top}, (const uint8_t *)({elems}), (size_t){n});"
                        ));
                        self.bump(&out.stk, &n);
                        self.l(format!("{} += {n};", out.lenlv));
                    }
                    return;
                }
                self.render_lit(out, "[");
                let (i, cnt, p) = (self.t(), self.t(), self.t());
                let pty = if v.typedelems {
                    self.ct(sub, false)
                } else {
                    "uint8_t".to_string()
                };
                let (len, elems) = (&v.len, &v.elems);
                self.l(format!("int64_t {cnt} = {len};\n{pty} *{p} = {elems};"));
                self.l(format!("for (int64_t {i} = 0; {i} < {cnt}; {i}++) {{"));
                self.ind += 1;
                self.push_sc(SC_PLAIN);
                self.l(format!("if ({i}) {{"));
                self.ind += 1;
                self.render_lit(out, ", ");
                self.ind -= 1;
                self.l("}");
                let mut el = if v.typedelems {
                    let mut el = raw_loc(format!("{p}[{i}]"), sub, true);
                    el.stk = lv.stk.clone();
                    el
                } else if self.is_fix(sub) {
                    self.bytes_loc(&format!("({p} + {i} * {})", self.fixed_size(sub)), sub, &lv)
                } else {
                    self.bytes_loc(&p, sub, &lv)
                };
                el.viaref = matches!(self.ast.types[sub].kind, TK::Ref { .. });
                self.render_loc(out, el, sub, true, c, ln);
                if !v.typedelems && !self.is_fix(sub) {
                    let sz = self.size_x(sub, &p);
                    self.l(format!("{p} += {sz};"));
                }
                self.pop_sc();
                self.ind -= 1;
                self.l("}");
                self.render_lit(out, "]");
            }
            TK::Struct { st, .. } => {
                let si = self.si(t);
                let mut name = String::new();
                crate::dump::dump_type(self.ast, t, &mut name, usize::MAX);
                self.render_lit(out, &format!("{name} {{ "));
                let f = self.ast.structs[st].fields.clone();
                let ft = self.ast.structinsts[si].ftypes.clone();
                self.render_fields(out, lv, &f, &ft, c, ln);
            }
            TK::Variant { .. } => self.render_variant(out, lv, t, c, ln),
            TK::Enum { en, varmode, .. } => {
                let (ei, ts) = (self.ei_of(t), self.tag_size(en));
                let ict = Self::int_ct(self.tag_store(en), false);
                let tag = if lv.val {
                    format!("{}.tag", lv.s)
                } else if varmode {
                    format!("*({ict} *)({})", lv.s)
                } else {
                    format!("(({} *)({}))->tag", self.ct(t, false), lv.s)
                };
                self.l(format!("switch ({tag}) {{"));
                let variants = self.ast.enums[en].variants.clone();
                for (vi, v) in variants.iter().enumerate() {
                    let (tc, vt) = (self.tag_const(ei, vi), self.variant_type(t, vi));
                    let mut pl = lv.clone();
                    pl.t = Some(vt);
                    self.l(format!("case {tc}: {{"));
                    self.ind += 1;
                    self.push_sc(SC_PLAIN);
                    if !crate::ast::decls::empty_layout(&v.fields) {
                        let sn = Self::sanitize(&v.name);
                        if lv.val {
                            pl.s = format!("{}.u.v_{sn}", lv.s);
                        } else {
                            let ptr = if varmode {
                                format!("(({}) + {ts})", lv.s)
                            } else {
                                let ct = self.ct(t, false);
                                format!("((uint8_t *)&(({ct} *)({}))->u.v_{sn})", lv.s)
                            };
                            pl = self.bytes_loc(&ptr, vt, &lv);
                        }
                        if !varmode && has_fmt {
                            let mut cp = self.t();
                            self.fixed_local(vt, &mut cp, &pl.s, false);
                            pl.s = cp;
                            pl.viaref = false;
                        }
                    }
                    self.render_variant(out, pl, vt, c, ln);
                    self.pop_sc();
                    self.ind -= 1;
                    self.l("break;\n}");
                }
                self.l("default: break;\n}");
            }
            _ => {
                let m = self.mangle(t);
                self.fail(ln, format!("cannot render a value of type {m}"));
            }
        }
        if nominal {
            self.rendering.pop();
        }
    }

    pub fn render_variant(&mut self, out: &mut Loc, lv: Loc, t: TypeId, c: NodeId, ln: Line) {
        let vi = match self.ast.types[t].kind {
            TypeKind::Variant { variant, .. } => variant.unwrap(),
            _ => unreachable!(),
        };
        let ei = self.ei_var(t);
        let en = self.ast.enuminsts[ei].en;
        let vname = self.ast.enums[en].variants[vi].name.clone();
        let f = self.ast.enums[en].variants[vi].fields.clone();
        let ft = self.ast.enuminsts[ei].vftypes[vi].clone();
        if f.is_empty() {
            return self.render_lit(out, &format!("{}.{vname}", self.ast.enums[en].name));
        }
        self.render_lit(out, &format!("{vname} {{ "));
        self.render_fields(out, lv, &f, &ft, c, ln);
    }

    pub fn ref_arg(&mut self, lv: &Loc, sub: TypeId, ln: Line) -> String {
        if self.is_resz(sub) {
            let (h, s) = (&lv.hdr, &lv.stk);
            let msg = "a format overload by reference needs a resizable with its own header";
            if h.is_empty() || s.is_empty() {
                self.fail(ln, msg);
            }
            return self.rref_of(h, s);
        }
        if self.is_bytes_t(sub) {
            let p = if lv.val { "(uint8_t *)&" } else { "" };
            return format!("{p}{}", lv.s);
        }
        let ct = self.ct(sub, false);
        if self.ast.types[lv.t.unwrap()].is_varint_t() {
            let (x, val) = (self.t(), self.load_loc(lv.clone(), sub, ln));
            self.l(format!("{ct} {x} = {val};"));
            return format!("&{x}");
        }
        if lv.val {
            format!("&{}", lv.s)
        } else {
            format!("({ct} *)({})", lv.s)
        }
    }

    pub fn pref_arg(&mut self, lv: &Loc, ln: Line) -> String {
        if lv.hdr.is_empty() || lv.stk.is_empty() || lv.fl.is_empty() || lv.flstk.is_empty() {
            self.fail(ln, "internal: a pool reference to storage that is no pool");
        }
        let p = self.t();
        self.l(format!(
            "gs_pref {p} = {{ &{}, {}, &{}, {} }};",
            lv.hdr, lv.stk, lv.fl, lv.flstk
        ));
        p
    }

    pub fn emit_user_format(&mut self, out: &mut Loc, lv: Loc, sp: FnSpecId, ln: Line) {
        assert!(!out.hdr.is_empty() && !out.stk.is_empty());
        self.push_sc(SC_PLAIN);
        let (outp, pool) = (self.is_pool_param(sp, 0), self.is_pool_param(sp, 1));
        let (h, s) = (&out.hdr, &out.stk);
        let r = if outp {
            self.pref_arg(out, ln)
        } else {
            self.rref_of(h, s)
        };
        let pt = self.ast.fnspecs[sp].arg_types[1];
        let mut arg = if pool {
            self.pref_arg(&lv, ln)
        } else if let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind {
            self.ref_arg(&lv, sub, ln)
        } else {
            self.load_loc(lv, pt, ln)
        };
        if self.is_large_fixed(pt) {
            arg = format!("&{}", self.snapshot(pt, &arg));
        }
        self.mark_flush("*");
        let ki = self.sinfo.get(&sp).cloned().unwrap_or_default();
        if ki.needssp {
            self.no_stack_across_cycle_call(sp, ln);
            self.note_stack_call(Some(sp), ln);
        }
        let mut args = Vec::new();
        self.push_arg(&mut args, self.ast.fnspecs[sp].arg_types[0], outp, &r);
        if self.is_large_fixed(pt) {
            args.push(arg);
        } else {
            self.push_arg(&mut args, pt, pool, &arg);
        }
        // A nested overload (a handler-bound copy) takes its captures.
        for &fv in &ki.freevars {
            self.emit_fv_arg(fv, &mut args);
        }
        args.extend(ki.needssp.then(|| self.sp_top()));
        args.extend(ki.located.then(|| self.caller_loc(ln)));
        self.l(format!("{}({});", ki.cname, args.join(", ")));
        self.mark_reload("*");
        self.pop_sc();
    }

    pub fn render_fn(&mut self, t: TypeId, ln: Line) -> String {
        let m = self.mangle(t);
        if let Some(name) = self.renderfns.get(&m) {
            return name.clone();
        }
        let name = self.unique(format!("gs_render_{m}"));
        self.renderfns.insert(m, name.clone());
        let vt = if self.is_resz(t) {
            "gs_rref".into()
        } else if self.is_bytes_t(t) {
            "uint8_t *".into()
        } else {
            format!("{} *", self.ct(t, false))
        };
        let sig = format!("static void {name}(gs_rref gs_out, {vt} gs_v)");
        let _ = writeln!(self.protos, "{sig};");
        self.renderqueue.push(RenderFnReq {
            t: Some(t),
            ln,
            sig,
        });
        name
    }

    pub fn emit_render_call(&mut self, out: &mut Loc, lv: &Loc, t: TypeId, ln: Line) {
        assert!(!out.hdr.is_empty() && !out.stk.is_empty());
        let f = self.render_fn(t, ln);
        self.mark_flush("*");
        let r = self.rref_of(&out.hdr, &out.stk);
        let arg = self.ref_arg(lv, t, ln);
        self.l(format!("{f}({r}, {arg});"));
        self.mark_reload("*");
    }

    pub fn emit_render_fn(&mut self, r: RenderFnReq) {
        self.curspec = None;
        self.reset_fn_state();
        self.spexpr = "0".to_string();
        self.push_sc(SC_FN);
        let u8_t = self.grow_u8();
        let mut out = self.fat_ref_loc("gs_out", u8_t);
        let t = r.t.unwrap();
        let v = if self.is_resz(t) {
            self.fat_ref_loc("gs_v", t)
        } else if self.is_bytes_t(t) {
            raw_loc("gs_v".into(), t, false)
        } else {
            raw_loc(self.pointee_lv("gs_v", t), t, true)
        };
        self.render_loc(&mut out, v, t, true, NodeId::default(), r.ln);
        self.cscopes.clear();
        assert_eq!(self.stkmax, 0);
        let mut body = std::mem::take(&mut self.body);
        let decls = self.hoist_aggregate_decls(&mut body);
        self.body = body;
        let body = prune_dead_locals(&format!("{decls}{}", self.body));
        let _ = writeln!(self.code, "{} {{\n{body}}}\n", r.sig);
    }

    pub fn rendered_loc(&mut self, a: NodeId) -> Loc {
        let is_call = matches!(self.ast.nodes[a].kind, NodeKind::Call { .. });
        let rt = (|| match self.ast.nodes[a].kind {
            NodeKind::Call { .. } => self.ast.nodes[a]
                .call_info
                .as_ref()?
                .ret_types
                .first()
                .copied(),
            NodeKind::InlineBlock { spec, .. } => {
                let rets = &self.ast.fnspecs[spec].rets;
                (rets.len() == 1).then(|| rets[0])
            }
            _ => None,
        })();
        let decay = rt.is_some_and(|t| {
            let sub = self.ast.types[t].ref_sub();
            self.ast.types[t].is_plain_ref()
                && sub.is_some_and(|s| !self.ast.types[s].is_varint_t())
        });
        if !decay {
            return self.gen_loc(a);
        }
        let (t, mut lv) = (rt.unwrap(), raw_loc(self.t(), rt.unwrap(), true));
        if is_call {
            let rets = self.emit_call(a, Dst::discard(), None);
            self.fixed_local(t, &mut lv.s, &rets[0], false);
        } else {
            self.fixed_local(t, &mut lv.s, "", false);
            self.gen_any(a, Dst::lvalue(&lv.s, Some(t)));
        }
        lv
    }

    pub fn render_to_temp(&mut self, a: NodeId, c: NodeId) -> Loc {
        let (mut b, lv) = (self.temp_builder(), self.rendered_loc(a));
        let (et, ln) = (self.ast.nodes[a].expr_type.unwrap(), self.ast.nodes[a].line);
        self.render_loc(&mut b, lv, et, false, c, ln);
        b
    }

    pub fn fmt_call(&mut self, a: NodeId, dst: &str) -> String {
        let t = self.ast.nodes[a].expr_type.expect("expr_type missing");
        let gx = self.gen_x(a);
        Self::fmt_prim_expr(&self.ast.types[t].kind, dst, &gx)
    }

    pub fn emit_format_into(&mut self, lv: Loc, a: NodeId, ln: Line, mut c: NodeId) {
        c = self.fmt_context(c, a);
        let (v, lvt) = (self.array_view(&lv), lv.t.expect("Loc t missing"));
        let (limited, t) = (
            self.ast.types[lvt].is_array_kind(ArrayKind::Limited),
            self.ast.nodes[a].expr_type.unwrap(),
        );
        if !self.simple_text(c, t) && !limited {
            let mut out = lv.clone();
            out.lenlv = v.lenlv;
            if out.hdr.is_empty() {
                self.fail(ln, "internal: format destination without a header");
            }
            let rloc = self.rendered_loc(a);
            self.render_loc(&mut out, rloc, t, false, c, ln);
            return;
        }
        let mut bytes =
            self.ast.types[t].array_sub().is_some() || self.ast.types[t].slice_sub().is_some();
        let n = self.t();
        let mut src = String::new();
        if !self.simple_text(c, t) {
            let b = self.render_to_temp(a, c);
            self.l(format!("int64_t {n} = {}.len;", b.hdr));
            src = format!("{}.base", b.hdr);
            bytes = true;
        } else if bytes {
            let se = self.gen_src_elems(a);
            self.l(format!("int64_t {n} = {};", se.n));
            src = format!("(const uint8_t *)({})", se.elems);
        } else if limited {
            src = self.t();
            self.l(format!("uint8_t {src}[GS_FMT_MAX];"));
            let call = self.fmt_call(a, &src);
            self.l(format!("int64_t {n} = {call};"));
        } else {
            let top = self.top(&lv.stk);
            let call = self.fmt_call(a, &top);
            self.l(format!("int64_t {n} = {call};"));
        }
        if limited || bytes {
            self.append_bytes(&lv, &src, &n, ln);
            return;
        }
        assert!(!lv.stk.is_empty());
        self.bump(&lv.stk, &n);
        self.l(format!("{} += {n};", v.lenlv));
    }

    pub fn emit_str(&mut self, c: NodeId, an: &[NodeId], d0: Dst, ln: Line) -> Vec<String> {
        self.emit_core_types();
        let (mut stk, mut lenlv) = (d0.s, d0.lenlv);
        let (mut pref, mut hdr, mut ls) = (String::new(), String::new(), IntStorage::U32);
        if d0.k != DstKind::Stack {
            let u8_t = self.grow_u8();
            hdr = self.rz_temp(u8_t, &mut stk);
            lenlv = format!("{hdr}.len");
        } else if lenlv.is_empty() {
            let t = match d0.t {
                Some(t) if self.ast.types[t].is_array_kind(ArrayKind::Var) => t,
                _ => self.fail(ln, "str() needs a resizable or variable-array destination"),
            };
            ls = self.len_store(t);
            pref = self.t();
            let top = self.top(&stk);
            self.l(format!("uint8_t *{pref} = {top};"));
            self.bump(&stk, &Self::prefix_bytes(ls).to_string());
        }
        let (elems, cnt) = (self.t(), self.t());
        let top = self.top(&stk);
        self.l(format!("uint8_t *{elems} = {top};\nint64_t {cnt} = 0;"));
        for &a in an {
            let (ctx, t, n) = (
                self.fmt_context(c, a),
                self.ast.nodes[a].expr_type.unwrap(),
                self.t(),
            );
            if !self.simple_text(ctx, t) {
                let b = self.render_to_temp(a, ctx);
                self.l(format!("int64_t {n} = {}.len;", b.hdr));
                let top = self.top(&stk);
                self.l(format!("GS_MEMCPY({top}, {}.base, (size_t){n});", b.hdr));
            } else if self.ast.types[t].array_sub().is_some()
                || self.ast.types[t].slice_sub().is_some()
            {
                let se = self.gen_src_elems(a);
                self.l(format!("int64_t {n} = {};", se.n));
                let (cp, top) = (Self::copy_fn(), self.top(&stk));
                self.l(format!(
                    "{cp}({top}, (const uint8_t *)({}), (size_t){n});",
                    se.elems
                ));
            } else {
                let top = self.top(&stk);
                let call = self.fmt_call(a, &top);
                self.l(format!("int64_t {n} = {call};"));
            }
            self.bump(&stk, &n);
            self.l(format!("{cnt} += {n};"));
        }
        if !pref.is_empty() {
            self.emit_prefix_patch(&pref, ls, &stk, &cnt, &elems);
        } else {
            self.l(format!("{lenlv} = {cnt};"));
        }
        (!hdr.is_empty()).then_some(hdr).into_iter().collect()
    }

    pub fn named_result(&self, b: NodeId, t: FnId, nr: usize, i: usize) -> Option<VarDefId> {
        crate::clone::walk::named_result_of(self.ast, b, t, nr, i, None)
    }

    pub fn detect_nrvo(&mut self, sp: FnSpecId) {
        self.nrvo.clear();
        let Some(b) = self.ast.fnspecs[sp].body else {
            return;
        };
        let (sf, rets) = (self.ast.fnspecs[sp].sf, self.ast.fnspecs[sp].rets.clone());
        for (j, &rt) in rets.iter().enumerate() {
            if !self.is_bytes_t(rt) {
                continue;
            }
            let cd = match self.named_result(b, sf, rets.len(), j) {
                Some(c) if !self.nrvo.contains_key(&c) => c,
                _ => continue,
            };
            let ct = self.ast.vardefs[cd].ty.expect("vardef ty missing");
            let (tct, trt) = (&self.ast.types[ct], &self.ast.types[rt]);
            let sub_eq = tct
                .sub()
                .zip(trt.sub())
                .is_some_and(|(a, b)| self.t_eq(a, b));
            let is_var = trt.is_array_kind(ArrayKind::Var);
            let rzarr = self.is_resz(ct) && tct.array_sub().is_some() && is_var && sub_eq;
            if !self.t_eq(ct, rt) && !rzarr {
                continue;
            }
            let nd = NrvoDest {
                stk: format!("gs_dst{j}"),
                prefix: rzarr,
                ls: if rzarr {
                    self.len_store(rt)
                } else {
                    IntStorage::U32
                },
                lenlv: if !rzarr {
                    format!("(*gs_rl{j})")
                } else {
                    Default::default()
                },
                fo: !rzarr && self.is_frame_obj(ct),
                ..Default::default()
            };
            self.nrvo.insert(cd, nd);
        }
    }
}

/// `PN__i0` as `PN`.
fn strip_instance(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("__i") {
        let digits = rest[i + 3..].bytes().take_while(u8::is_ascii_digit).count();
        out.push_str(&rest[..i]);
        if digits == 0 {
            out.push_str("__i");
        }
        rest = &rest[i + 3 + digits..];
    }
    out.push_str(rest);
    out
}
