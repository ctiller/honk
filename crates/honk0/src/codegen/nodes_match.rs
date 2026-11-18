use super::match_range::match_range;
use super::state::*;
use crate::ast::*;

impl<'a> CodeGen<'a> {
    fn match_tag(
        &mut self,
        scr: NodeId,
        et: TypeId,
        en: EnumId,
        isref: bool,
    ) -> (String, String, String) {
        let vm = matches!(
            self.ast.types[et].kind,
            TypeKind::Enum { varmode: true, .. }
        );
        if !vm && !isref {
            let s = self.gen_x(scr);
            let snap = if Self::is_cname(&s) {
                s
            } else {
                self.snapshot(et, &s)
            };
            return (String::new(), snap.clone(), format!("{snap}.tag"));
        }
        let mut rz_len = String::new();
        let ptr = if self.is_resz(et) {
            let mut lv = self.gen_loc(scr);
            self.deref_if_ref(&mut lv);
            if !lv.hdr.is_empty() {
                rz_len = self.rz_len_lv(et, &lv.hdr);
            }
            lv.s
        } else if isref {
            let x = self.gen_pure(scr);
            if vm { x } else { format!("((uint8_t *){x})") }
        } else {
            self.gen_ptr(scr, None)
        };
        let tg = if vm {
            format!("*({} *){ptr}", Self::int_ct(self.tag_store(en), false))
        } else {
            format!("(({} *){ptr})->tag", self.ct(et, true))
        };
        // A resizable scrutinee's tail length, which its payload's binder
        // takes (language §3.5).
        (ptr, rz_len, tg)
    }

    fn bind_match_arm(
        &mut self,
        arm: &MatchArm,
        et: TypeId,
        en: EnumId,
        sv: &str,
        p: &str,
        isref: bool,
    ) {
        let (binder, v) = (arm.binder.unwrap(), arm.variants[0]);
        let nominal = matches!(self.ast.types[et].kind, TypeKind::Variant { .. });
        let vt = if nominal {
            et
        } else {
            self.variant_type(et, v)
        };
        let mut bn = self.local_name(binder);
        let v_nm = Self::sanitize(&self.ast.enums[en].variants[v].name);
        let (vm, ts) = (
            matches!(
                self.ast.types[et].kind,
                TypeKind::Enum { varmode: true, .. }
            ),
            self.tag_size(en),
        );
        let payload = match (nominal, vm, isref) {
            (true, _, _) => p.to_string(),
            (_, true, _) => format!("({p} + {ts})"),
            (_, false, true) => {
                let ct = self.ct(et, true);
                format!("((uint8_t *)&(({ct} *){p})->u.v_{v_nm})")
            }
            _ => String::new(),
        };
        if (vm || nominal)
            && self.is_resz(vt)
            && !sv.is_empty()
            && !arm.pat.as_ref().is_some_and(|pt| pt.by_ref)
        {
            // A resizable payload binds by value as a header over the
            // payload in place: its layout is a resizable struct's.
            self.l(format!(
                "gs_rhdr {bn};\n{bn}.base = {payload};\n{bn}.len = {sv};"
            ));
        } else if arm.pat.as_ref().is_some_and(|pt| pt.by_ref) {
            let ty = if self.is_bytes_t(vt) {
                "uint8_t".into()
            } else {
                self.ct(vt, true)
            };
            self.l(format!("{ty} *{bn} = ({ty} *)({payload});"));
        } else if nominal && self.is_bytes_t(vt) {
            self.l(format!("uint8_t *{bn} = {payload};"));
        } else if self.is_bytes_t(vt) {
            let stk = self.alloc_stk(true);
            let top = self.top(&stk);
            let sz = self.t();
            let szx = self.size_x(vt, &payload);
            self.l(format!("uint8_t *{bn} = {top};\nint64_t {sz} = {szx};"));
            self.l(format!("GS_MEMCPY({top}, {payload}, (size_t){sz});"));
            self.save_base(true, &stk, &bn);
            self.vstk.insert(binder, stk.clone());
            self.bump(&stk, &sz);
        } else if Self::empty_layout(&self.ast.enums[en].variants[v].fields) {
            self.fixed_local(vt, &mut bn, "{0}", false);
        } else {
            let init = if payload.is_empty() {
                format!("{sv}.u.v_{v_nm}")
            } else {
                format!("*({} *)({payload})", self.ct(vt, true))
            };
            self.fixed_local(vt, &mut bn, &init, true);
        }
        self.vnames.insert(binder, bn);
    }

    pub(super) fn cg_match_any(&mut self, n: NodeId, d: &Dst) {
        let (scrutinee, arms) = match self.ast.nodes[n].kind.clone() {
            NodeKind::MatchExpr { scrutinee, arms } => (scrutinee, arms),
            _ => unreachable!(),
        };
        let st = self.ast.nodes[scrutinee].expr_type.unwrap();
        let (payload_type, by_ref) = match self.ast.types[st].kind {
            TypeKind::Ref { sub, .. } => (sub, true),
            _ => (st, false),
        };
        if let TypeKind::Variant { adt, variant, name } = self.ast.types[payload_type].kind.clone()
        {
            let ei = self.ei_of(adt);
            let en = self.ast.enuminsts[ei].en;
            let vi = variant.unwrap_or_else(|| self.ast.enums[en].find_variant(&name).unwrap());
            let mut len = String::new();
            let ptr = if self.is_resz(payload_type) {
                let mut lv = self.gen_loc(scrutinee);
                self.deref_if_ref(&mut lv);
                if !lv.hdr.is_empty() {
                    len = self.rz_len_lv(payload_type, &lv.hdr);
                }
                lv.s
            } else if by_ref {
                self.gen_pure(scrutinee)
            } else if self.is_bytes_t(payload_type) {
                self.gen_ptr(scrutinee, None)
            } else {
                let value = self.gen_x(scrutinee);
                let value = if Self::is_cname(&value) {
                    value
                } else {
                    self.snapshot(payload_type, &value)
                };
                format!("&{value}")
            };
            let p = self.t();
            self.l(format!("uint8_t *{p} = (uint8_t *)({ptr});"));
            let arm = arms
                .iter()
                .find(|arm| {
                    arm.variants.contains(&vi)
                        || arm.pat.as_ref().is_some_and(|pat| pat.is_wildcard)
                })
                .expect("validated variant match is exhaustive");
            self.l("{");
            self.in_scope(|cg| {
                if let Some(pattern) = &arm.pat {
                    cg.coverage_hit(pattern.at, "match_arm");
                }
                if arm.binder.is_some() {
                    cg.bind_match_arm(arm, payload_type, en, &len, &p, by_ref);
                } else {
                    cg.l(format!("(void){p};"));
                }
                if let Some(body) = arm.body {
                    cg.gen_any(body, d.clone());
                }
            });
            self.l("}");
            self.termjump = false;
            return;
        }
        let et_opt = match self.ast.types[st].kind {
            TypeKind::Ref { sub, .. }
                if matches!(self.ast.types[sub].kind, TypeKind::Enum { .. }) =>
            {
                Some((sub, true))
            }
            TypeKind::Enum { .. } => Some((st, false)),
            _ => None,
        };
        let Some((et, isref)) = et_opt else {
            let (x, sct) = (self.gen_pure(scrutinee), self.ct(st, true));
            let xs = format!("({sct})({x})");
            for (i, arm) in arms.iter().enumerate() {
                let pfx = if i == 0 { "" } else { "} else " };
                let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
                if is_wild {
                    self.l(if i == 0 { "{" } else { "} else {" });
                } else {
                    let min = int_range(self.int_storage_of(st)).0;
                    let conds: Vec<_> = arm
                        .ranges
                        .iter()
                        .map(|r| match_range(&xs, &sct, r, min))
                        .collect();
                    self.l(format!("{pfx}if ({}) {{", conds.join(" || ")));
                }
                self.in_scope(|cg| {
                    if let Some(pattern) = &arm.pat {
                        cg.coverage_hit(pattern.at, "match_arm");
                    }
                    if let Some(b) = arm.body {
                        cg.gen_any(b, d.clone());
                    }
                });
            }
            if !arms.is_empty() {
                self.l("}");
            }
            self.termjump = false;
            return;
        };
        let en = match self.ast.types[et].kind {
            TypeKind::Enum { en, .. } => en,
            _ => unreachable!(),
        };
        let ei = self.ei_of(et);
        let (p, sv, tag) = self.match_tag(scrutinee, et, en, isref);
        self.l(format!("switch ({tag}) {{"));
        let mut haswild = false;
        for arm in &arms {
            let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
            haswild |= is_wild;
            let mut cases = String::new();
            if is_wild {
                cases = "default: ".into();
            } else {
                for &v in &arm.variants {
                    cases += &format!("case {}: ", self.tag_const(ei, v));
                }
            }
            self.l(format!("{cases}{{"));
            self.in_scope(|cg| {
                if let Some(pattern) = &arm.pat {
                    cg.coverage_hit(pattern.at, "match_arm");
                }
                if arm.binder.is_some() {
                    cg.bind_match_arm(arm, et, en, &sv, &p, isref);
                }
                if let Some(b) = arm.body {
                    cg.gen_any(b, d.clone());
                }
            });
            self.l("} break;");
        }
        if !haswild {
            let loc = self.loc_args(self.ast.nodes[n].line);
            self.l(format!("default: GS_UNREACHABLE({loc});"));
        }
        self.l("}");
        self.termjump = false;
    }
}
