//! A call dispatched on an ADT argument's variant (language §8.2): a
//! switch on its tag calling each case with the payload.

use crate::ast::*;

use super::calls::{free_var_arg, get_call_dst};
use super::state::*;

impl CodeGen<'_> {
    pub fn emit_dispatch(
        &mut self,
        c: NodeId,
        d0: Dst,
        alldst: Option<&mut Vec<Dst>>,
    ) -> Vec<String> {
        let ci = self.ast.nodes[c].call_info.as_ref().unwrap().clone();
        let (sp0, pos) = (ci.dispatch[0], ci.dispatch_arg as usize);
        let an = self.call_arg_nodes(c, self.ast.fnspecs[sp0].params.len());
        let sn = an[pos];
        let st = self.ast.nodes[sn].expr_type.expect("sn expr_type");
        let (enumtype, isref) = match self.ast.types[st].kind {
            TypeKind::Ref { sub, .. } => (sub, true),
            _ => (st, false),
        };
        let (en_id, varmode, ei) = match self.ast.types[enumtype].kind {
            TypeKind::Enum {
                en, varmode, inst, ..
            } => (en, varmode, inst.unwrap()),
            _ => unreachable!(),
        };
        let (en_len, ts) = (self.ast.enums[en_id].variants.len(), self.tag_size(en_id));
        let (mut p, mut copied, mut sv, mut tag) =
            (String::new(), String::new(), String::new(), String::new());
        let mut snap = vec![String::new(); en_len];
        let mut rz_len = String::new();
        let mut shared = vec![Vec::new(); an.len()];
        for (i, &arg_node) in an.iter().enumerate() {
            if i != pos {
                self.emit_arg(sp0, i, arg_node, &mut shared[i], true);
            } else if varmode && self.is_resz(enumtype) {
                (p, rz_len) = self.rz_scrutinee(sn, enumtype);
                tag = format!("*({} *){p}", Self::int_ct(self.tag_store(en_id), true));
            } else if varmode {
                p = if isref {
                    let (x, t, ct) = (self.gen_x(sn), self.t(), self.ct(st, true));
                    self.l(format!("{ct} {t} = {x};"));
                    t
                } else {
                    self.gen_ptr(sn, None)
                };
                tag = format!("*({} *){p}", Self::int_ct(self.tag_store(en_id), true));
                let wholecopy = (0..ci.dispatch.len()).any(|vi| {
                    let dsp = ci.dispatch[vi];
                    let ptk = &self.ast.types[self.ast.fnspecs[dsp].arg_types[pos]].kind;
                    if matches!(ptk, TypeKind::Ref { .. }) {
                        false
                    } else {
                        let vt = self.variant_type(enumtype, vi);
                        self.is_bytes_t(vt)
                    }
                });
                if wholecopy {
                    let mut stk = String::new();
                    copied = self.bytes_temp(&mut stk);
                    let (sz, expr, top) = (self.t(), self.size_x(enumtype, &p), self.top(&stk));
                    self.l(format!("int64_t {sz} = {expr};"));
                    self.l(format!("GS_MEMCPY({top}, {p}, (size_t){sz});"));
                    self.bump(&stk, &sz);
                } else {
                    for (vi, snap_item) in snap.iter_mut().enumerate().take(en_len) {
                        let pt = self.ast.fnspecs[ci.dispatch[vi]].arg_types[pos];
                        let empty = Self::empty_layout(&self.ast.enums[en_id].variants[vi].fields);
                        if matches!(self.ast.types[pt].kind, TypeKind::Ref { .. }) || empty {
                            continue;
                        }
                        let (vt, tagk) = (self.variant_type(enumtype, vi), self.tag_const(ei, vi));
                        let (mut snap_t, vct) = (self.t(), self.ct(vt, true));
                        self.fixed_local(vt, &mut snap_t, "{0}", false);
                        self.l(format!(
                            "if ({tag} == {tagk}) {snap_t} = *({vct} *)({p} + {ts});"
                        ));
                        *snap_item = snap_t;
                    }
                }
            } else {
                sv = self.t();
                let val = self.gen_xd(sn, enumtype);
                self.fixed_local(enumtype, &mut sv, &val, false);
                tag = format!("{sv}.tag");
            }
        }

        let sp0_rets = self.ast.fnspecs[sp0].rets.clone();
        let mut retex = vec![String::new(); sp0_rets.len()];
        let (mut dststk, mut dstlen) = (retex.clone(), retex.clone());
        let mut reprefix = Dst::default();
        let alldst_ref = alldst.as_deref().map(|v| v.as_slice());
        for (i, &rt) in sp0_rets.iter().enumerate() {
            let dd = get_call_dst(i, &d0, alldst_ref);
            if self.is_resz(rt) {
                (dststk[i], dstlen[i]) = self.prep_resz_dst(&dd, rt, &mut retex[i]);
            } else if self.is_bytes_t(rt) {
                let mut stk = String::new();
                retex[i] = self.bytes_result_base(&dd, &mut stk);
                if i == 0 && self.needs_reprefix(&dd, rt) {
                    reprefix = dd;
                }
                dststk[i] = stk;
            } else if self.needs_result_location(rt)
                && dd.k == DstKind::LValue
                && dd.t.is_some_and(|dt| self.t_eq(rt, dt))
            {
                retex[i] = dd.s;
            } else {
                let mut tv = self.t();
                self.fixed_local(rt, &mut tv, "", false);
                retex[i] = tv;
            }
        }

        let ln = self.ast.nodes[c].line;
        self.l(format!("switch ({tag}) {{"));
        for (vi, snap_vi) in snap.iter().enumerate().take(en_len) {
            let sp = ci.dispatch[vi];
            let (ki, tagk) = (self.sinfo[&sp].clone(), self.tag_const(ei, vi));
            self.l(format!("case {tagk}: {{"));
            self.ind += 1;
            self.push_sc(SC_PLAIN);
            let vt = self.variant_type(enumtype, vi);
            let ptype = self.ast.fnspecs[sp].arg_types[pos];
            let byref = matches!(self.ast.types[ptype].kind, TypeKind::Ref { .. });
            let payload = if varmode {
                // (A resizable scrutinee's payload is read in place.)
                let b = if byref || !rz_len.is_empty() {
                    &p
                } else {
                    &copied
                };
                format!("({b} + {ts})")
            } else {
                String::new()
            };
            let vfields = self.ast.enums[en_id].variants[vi].fields.clone();
            let vname = self.ast.enums[en_id].variants[vi].name.clone();
            let varg = if self.is_bytes_t(vt) {
                payload
            } else if byref {
                let (tv, vct) = (self.t(), self.ct(vt, true));
                self.l(format!("{vct} *{tv} = ({vct} *)({payload});"));
                tv
            } else if Self::empty_layout(&vfields) {
                let mut tv = self.t();
                self.fixed_local(vt, &mut tv, "{0}", false);
                tv
            } else if !snap_vi.is_empty() {
                snap_vi.clone()
            } else {
                let mut tv = self.t();
                let init = if !payload.is_empty() {
                    format!("*({} *)({payload})", self.ct(vt, true))
                } else {
                    format!("{sv}.u.v_{}", Self::sanitize(&vname))
                };
                self.fixed_local(vt, &mut tv, &init, false);
                tv
            };
            let mut args = Vec::new();
            for (i, sh) in shared.iter().enumerate() {
                if i != pos {
                    args.extend_from_slice(sh);
                    continue;
                }
                let pt = self.ast.fnspecs[sp].arg_types[i];
                if self.is_resz(pt) {
                    if rz_len.is_empty() {
                        self.fail(ln, "resizable by-value dispatch payloads are unsupported");
                    }
                    args.extend(self.rz_payload_arg(&p, ts, &rz_len));
                    continue;
                }
                if self.is_large_fixed(pt) {
                    args.push(format!("&{varg}"));
                } else {
                    self.push_arg(&mut args, pt, self.is_pool_param(sp, i), &varg);
                }
            }
            for &fv in &ki.freevars {
                let actual = free_var_arg(self.ast, c, fv);
                self.emit_fv_arg(actual, &mut args);
            }
            for (i, &rt) in sp0_rets.iter().enumerate() {
                if self.is_resz(rt) {
                    args.extend([dststk[i].clone(), format!("&{}", dstlen[i])]);
                } else if self.is_bytes_t(rt) {
                    args.push(dststk[i].clone());
                } else if i as i32 != ki.cret {
                    args.push(format!("&{}", retex[i]));
                }
            }
            if ki.needssp {
                self.no_stack_across_cycle_call(sp, ln);
                self.note_stack_call(Some(sp), ln);
                args.push(self.sp_top());
            }
            if ki.located {
                args.push(self.caller_loc(ln));
            }
            self.cycle_stack_check(sp);
            let argstr = args.join(", ");
            let reach = self.sync_reach(Some(sp), &args, &an);
            self.mark_flush(&reach);
            if ki.cret >= 0 {
                self.l(format!(
                    "{} = {}({argstr});",
                    retex[ki.cret as usize], ki.cname
                ));
            } else {
                self.l(format!("{}({argstr});", ki.cname));
            }
            self.mark_reload(&reach);
            if ki.hasrf {
                self.emit_rf_check(sp);
            }
            self.pop_sc();
            self.ind -= 1;
            self.l("} break;");
        }
        let loc = self.loc_args(ln);
        self.l(format!("default: GS_UNREACHABLE({loc});"));
        self.l("}");
        if reprefix.t.is_some() {
            self.emit_reprefix(sp0, &reprefix, &retex[0], "");
        }
        retex
    }
}
