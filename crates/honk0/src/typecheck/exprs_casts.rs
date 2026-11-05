use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::walk::loc_of_node;
use crate::diag::Diagnostic;
use crate::token::IntStorage;

use super::diag_subst::*;
use super::exprs_num::implicit_int;
use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn in_generic_code(&self) -> bool {
        let generic = |sf: Option<FnId>| sf.is_some_and(|id| self.ast.functions[id].is_generic());
        let mut i = self.frames.len() as isize - 1;
        while i >= 0 {
            let fr = &self.frames[i as usize];
            if fr.isfunval && !fr.isdefault {
                return true;
            }
            if generic(fr.sf) || generic(fr.defaultfn) {
                return true;
            }
            let mut sp = fr.lexspec;
            while let Some(spec_id) = sp {
                let spec = &self.ast.fnspecs[spec_id];
                if !spec.bindings.is_empty() || generic(Some(spec.sf)) {
                    return true;
                }
                sp = spec.lex_parent;
            }
            if fr.isdefault || fr.lexframe < 0 || fr.lexframe >= i {
                return false;
            }
            i = fr.lexframe;
        }
        false
    }

    pub fn converts(&mut self, v: &Val, t: TypeId) -> bool {
        let Some(v_ty) = v.ty else { return false };
        let vt = self.load_type(v_ty);
        match self.ast.types[t].kind {
            TypeKind::PrimInt(ts) => {
                let TypeKind::PrimInt(vts) = self.ast.types[vt].kind else {
                    return false;
                };
                if let Some(t_ix) = &self.ast.types[t].ix {
                    return self.ast.types[vt].ix.as_ref().is_some_and(|vt_ix| {
                        vt_ix.arr == t_ix.arr && (t_ix.upto || !vt_ix.upto) && implicit_int(vts, ts)
                    });
                }
                if vts == ts {
                    return true;
                }
                if v.ck == ConstKind::Int || (v.litint && ts != IntStorage::Varint) {
                    return if v.litint {
                        Self::consts_fit(v, ts)
                    } else {
                        fits_int_storage(v.ival, v.uns, ts)
                    };
                }
                if ts == IntStorage::Varint {
                    return vts != IntStorage::U64;
                }
                implicit_int(vts, ts)
            }
            TypeKind::PrimFloat { is_f32: t_f32 } => {
                if is_int_t(&self.ast.types[vt]) {
                    return true;
                }
                let TypeKind::PrimFloat { is_f32: vt_f32 } = self.ast.types[vt].kind else {
                    return false;
                };
                vt_f32 == t_f32 || (if t_f32 { self.lit_float(v) } else { vt_f32 })
            }
            _ => false,
        }
    }

    pub fn same_num_val(&mut self, a: &Val, b: &Val) -> bool {
        let (Some(at), Some(bt)) = (a.ty, b.ty) else {
            return false;
        };
        let lat = self.load_type(at);
        let lbt = self.load_type(bt);
        if !self.same_num(Some(lat), Some(lbt)) {
            return false;
        }
        if a.ck != b.ck
            || a.litfloat != b.litfloat
            || a.litint != b.litint
            || a.flexint != b.flexint
            || a.r#unsized != b.r#unsized
            || a.notconst != b.notconst
        {
            return false;
        }
        if a.notconst && a.litlo != b.litlo {
            return false;
        }
        if a.ck == ConstKind::Int && (a.ival != b.ival || a.uns != b.uns) {
            return false;
        }
        if a.ck == ConstKind::Flt && a.fval != b.fval {
            return false;
        }
        !a.litint || (a.litlo == b.litlo && a.lithi == b.lithi)
    }

    pub fn same_reach(&mut self, a: &CastAlt, at: TypeId, typed: bool) -> bool {
        let cv = &a.operand;
        let Some(cv_ty) = cv.ty else { return false };
        let st = self.load_type(cv_ty);
        let cast_nid = a.cast.unwrap();
        let (child, tt) = match &self.ast.nodes[cast_nid].kind {
            NodeKind::AsCast { expr, ty, .. } => {
                (*expr, self.ast.nodes[cast_nid].to_type.unwrap_or(*ty))
            }
            _ => unreachable!(),
        };
        if (cv.litfloat && cv.ck == ConstKind::None) || cv.litint {
            return self.same_num(Some(st), Some(tt)) && self.same_num(Some(tt), Some(at));
        }
        if typed && is_branch_construct(self.ast, child) && !self.same_num(Some(st), Some(at)) {
            return false;
        }
        let rounds = if is_int_t(&self.ast.types[st]) {
            matches!(self.ast.types[tt].kind, TypeKind::PrimFloat { .. })
        } else {
            !self.same_num(Some(st), Some(tt))
        };
        !rounds || self.same_num(Some(tt), Some(at))
    }

    pub fn reaches_cast(&mut self, a: &CastAlt, at: TypeId, typed: bool) -> bool {
        if a.pending {
            a.settle.is_none() || self.same_num(Some(at), a.settle)
        } else {
            self.same_reach(a, at, typed)
        }
    }

    pub fn note_cast(&mut self, x: NodeId, raw: &Val, cv: &Val, v: &Val) {
        let (child, to_type) = match &self.ast.nodes[x].kind {
            NodeKind::AsCast { expr, ty, .. } => (*expr, self.ast.nodes[x].to_type.unwrap_or(*ty)),
            _ => unreachable!(),
        };
        let removable = !self.in_generic_code() && self.converts(cv, to_type);
        if let Some(a) = self.castalts.get(&child).cloned() {
            let same = if a.pending {
                a.settle.is_none() || !is_f32(&self.ast.types[a.settle.unwrap()])
            } else {
                self.same_reach(&a, to_type, false)
            };
            let reason = if same {
                self.cast_reason(&a, a.reach.unwrap_or(to_type), !a.pending)
            } else {
                String::new()
            };
            let dependson = if removable {
                self.ast.nodes[x].origin.or(Some(x))
            } else {
                None
            };
            self.cast_verdict(&a, &reason, dependson);
        }
        if !removable {
            return;
        }
        let a = CastAlt {
            cast: Some(x),
            operand: cv.clone(),
            raw: raw.clone(),
            alt: cv.clone(),
            pending: false,
            settle: None,
            reach: None,
        };
        self.castalts.insert(x, a);
        if !self.same_num_val(cv, v) {
            self.casttyped.insert(x);
        }
    }

    pub fn follow_cast(&mut self, n: NodeId, a: &CastAlt, tv: &Val, v: &Val, at: Option<TypeId>) {
        if tv.ty.is_none() {
            return self.cast_verdict(a, "", None);
        }
        let mut next = a.clone();
        next.alt = tv.clone();
        next.pending = true;
        let v_ty = v.ty.unwrap();
        if tv.litfloat
            && !v.litfloat
            && matches!(self.ast.types[v_ty].kind, TypeKind::PrimFloat { .. })
        {
            let cv = &a.operand;
            let settle = if a.pending {
                a.settle
            } else if cv.litfloat && cv.ck == ConstKind::None {
                cv.ty.map(|t| self.load_type(t))
            } else {
                let cast_id = a.cast.unwrap();
                match &self.ast.nodes[cast_id].kind {
                    NodeKind::AsCast { ty, .. } => {
                        Some(self.ast.nodes[cast_id].to_type.unwrap_or(*ty))
                    }
                    _ => unreachable!(),
                }
            };
            let Some(settle_t) = settle else {
                return self.cast_verdict(a, "", None);
            };
            let lv_ty = self.load_type(v_ty);
            if !self.same_num(Some(settle_t), Some(lv_ty)) || !self.reaches_cast(a, settle_t, false)
            {
                return self.cast_verdict(a, "", None);
            }
            next.settle = Some(settle_t);
            next.reach = Some(a.reach.unwrap_or(settle_t));
        } else {
            let Some(at_t) = at else {
                return self.cast_verdict(a, "", None);
            };
            if !self.reaches_cast(a, at_t, false) {
                return self.cast_verdict(a, "", None);
            }
            if self.same_num_val(tv, v) {
                let reason = self.cast_reason(a, a.reach.unwrap_or(at_t), false);
                return self.cast_verdict(a, &reason, None);
            }
            let ltv = self.load_type(tv.ty.unwrap());
            let lv = self.load_type(v_ty);
            if !self.same_num(Some(ltv), Some(lv))
                || tv.litfloat
                || v.litfloat
                || tv.litint
                || v.litint
                || tv.flexint
                || v.flexint
            {
                return self.cast_verdict(a, "", None);
            }
            next.settle = None;
            next.reach = Some(a.reach.unwrap_or(at_t));
        }
        self.castalts.insert(n, next);
        self.casttyped.insert(n);
    }

    pub fn judge_binary_casts(
        &mut self,
        b: NodeId,
        operands: (NodeId, NodeId),
        lv: &Val,
        rv: &Val,
        v: &Val,
        ct: Option<TypeId>,
    ) {
        let (l, r) = operands;
        let cmp =
            v.ty.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::PrimBool));
        let same = |tc: &mut Self, tv: &Val, tct: Option<TypeId>| -> bool {
            tv.ty.is_some()
                && (if cmp {
                    tc.same_num(tct, ct)
                } else {
                    tc.same_num_val(tv, v)
                })
        };
        let mut alts = [CastAlt::default(), CastAlt::default()];
        let mut tvs = [Val::default(), Val::default()];
        let mut tcts = [None, None];
        let mut has = [false, false];
        let mut alone = [false, false];

        for s in 0..2 {
            let node = if s != 0 { r } else { l };
            let Some(alt) = self.castalts.get(&node).cloned() else {
                continue;
            };
            has[s] = true;
            alts[s] = alt;
            let left_v = if s != 0 {
                lv.clone()
            } else {
                alts[s].alt.clone()
            };
            let right_v = if s != 0 {
                alts[s].alt.clone()
            } else {
                rv.clone()
            };
            tvs[s] = self.numeric_binary(b, left_v, right_v, &mut tcts[s], true);
            alone[s] = same(self, &tvs[s], tcts[s])
                && tcts[s].is_some_and(|t| self.reaches_cast(&alts[s], t, false));
        }
        let both = self.casttyped.contains(&l) && self.casttyped.contains(&r);
        let mut together = false;
        if both {
            let mut tct = None;
            let tv =
                self.numeric_binary(b, alts[0].alt.clone(), alts[1].alt.clone(), &mut tct, true);
            together = same(self, &tv, tct)
                && tct.is_some_and(|t| {
                    self.reaches_cast(&alts[0], t, false) && self.reaches_cast(&alts[1], t, false)
                });
        }
        for s in 0..2 {
            if !has[s] {
                continue;
            }
            let a = &alts[s];
            if !cmp && !both {
                let tv_s = tvs[s].clone();
                self.follow_cast(b, a, &tv_s, v, tcts[s]);
                continue;
            }
            let redundant =
                alone[s] && (!both || together || (if s != 0 { true } else { !alone[1] }));
            let reason = if redundant {
                let reach = a.reach.or(tcts[s]).unwrap();
                self.cast_reason(a, reach, false)
            } else {
                String::new()
            };
            self.cast_verdict(a, &reason, None);
        }
    }

    pub fn judge_unary_cast(&mut self, u: NodeId, c: NodeId, r: &Val) {
        let Some(a) = self.castalts.get(&c).cloned() else {
            return;
        };
        let tr = self.numeric_unary(u, &a.alt, true);
        let at = tr.ty.map(|t| self.load_type(t));
        self.follow_cast(u, &a, &tr, r, at);
    }

    pub fn judge_cast_at(&mut self, n: NodeId, dt_opt: Option<TypeId>, v: &Val) {
        let Some(a) = self.castalts.get(&n).cloned() else {
            return;
        };
        let tv = &a.alt;
        let dt;
        let same = if self.builtinfallback.contains(&n) {
            dt = self.ast.void_type;
            false
        } else if dt_opt.is_none() || dt_opt == Some(self.ast.void_type) {
            dt = self.load_type(v.ty.unwrap());
            self.same_num_val(tv, v)
        } else {
            dt = dt_opt.unwrap();
            (is_int_t(&self.ast.types[dt])
                || matches!(self.ast.types[dt].kind, TypeKind::PrimFloat { .. }))
                && self.converts(tv, dt)
                && self.reaches_cast(&a, dt, true)
        };
        let reason = if same {
            self.cast_reason(&a, a.reach.unwrap_or(dt), false)
        } else {
            String::new()
        };
        self.cast_verdict(&a, &reason, None);
    }

    pub fn cast_reason(&mut self, a: &CastAlt, reach: TypeId, bycast: bool) -> String {
        let cv = &a.operand;
        let st = self.load_type(cv.ty.unwrap());
        let cast_nid = a.cast.unwrap();
        let (child, tt) = match &self.ast.nodes[cast_nid].kind {
            NodeKind::AsCast { expr, ty, .. } => {
                (*expr, self.ast.nodes[cast_nid].to_type.unwrap_or(*ty))
            }
            _ => unreachable!(),
        };
        let what = self.expr_str(child);
        let an = |tc: &mut Self, t: TypeId| {
            let s = tc.type_str(t);
            let prefix = if s.starts_with('i') || s.starts_with('f') {
                "an "
            } else {
                "a "
            };
            format!("{prefix}{s}")
        };
        let literal = cv.ck != ConstKind::None || cv.litint || cv.litfloat;
        if !literal && self.same_num(Some(st), Some(tt)) {
            let tts = self.type_str(tt);
            return format!("{what} is already {tts}");
        }
        if bycast {
            let reach_s = self.type_str(reach);
            return format!("the cast to {reach_s} around it converts {what} as well");
        }
        if !literal && self.same_num(Some(st), Some(reach)) {
            let reach_s = self.type_str(reach);
            return format!("{what} is already {reach_s} here");
        }
        if cv.ck == ConstKind::Int && is_int_t(&self.ast.types[reach]) {
            let cstr = Self::const_str(cv);
            let reach_s = self.type_str(reach);
            let left = if cv.constfrom.is_some() {
                format!("{what} is {cstr}, which")
            } else {
                cstr
            };
            return format!("{left} fits {reach_s} here");
        }
        if cv.ck != ConstKind::None || cv.litfloat {
            let an_reach = an(self, reach);
            return format!("{what} is {an_reach} here");
        }
        if cv.litint {
            let reach_s = self.type_str(reach);
            return format!(
                "its constants {} to {} fit {reach_s} here",
                cv.litlo, cv.lithi
            );
        }
        let an_st = an(self, st);
        let reach_s = self.type_str(reach);
        format!("{an_st} converts to {reach_s} implicitly here")
    }

    pub fn cast_verdict(&mut self, a: &CastAlt, reason: &str, dependson: Option<NodeId>) {
        if self.quiet {
            return;
        }
        let cast_id = a.cast.unwrap();
        let origin_id = self.ast.nodes[cast_id].origin.unwrap_or(cast_id);
        let mut w = Warning {
            cast: Some(origin_id),
            redundant: !reason.is_empty(),
            ..Default::default()
        };
        if w.redundant {
            let (unchecked, ty) = match &self.ast.nodes[cast_id].kind {
                NodeKind::AsCast { unchecked, ty, .. } => {
                    (*unchecked, self.ast.nodes[cast_id].to_type.unwrap_or(*ty))
                }
                _ => (false, 0),
            };
            let as_prefix = if unchecked { "as! " } else { "as " };
            let ty_s = self.type_str(ty);
            w.diag = Diagnostic::from_loc(
                loc_of_node(self.ast, cast_id).into(),
                format!("redundant `{as_prefix}{ty_s}`: {reason}"),
                Vec::new(),
            );
            w.dependson = dependson;
        }
        if self.warnings_held() {
            self.cur.pendingwarnings.push(w);
        } else {
            self.castverdicts.push(w);
        }
    }

    pub fn report_redundant_casts(&mut self) {
        self.flush_warnings();
        struct Tally {
            first: usize,
            needed: bool,
            deps: Vec<NodeId>,
        }
        let mut tally: HashMap<NodeId, Tally> = HashMap::new();
        for (i, w) in self.castverdicts.iter().enumerate() {
            let Some(cast) = w.cast else { continue };
            let t = tally.entry(cast).or_insert(Tally {
                first: usize::MAX,
                needed: false,
                deps: Vec::new(),
            });
            if !w.redundant {
                t.needed = true;
                continue;
            }
            if let Some(dep) = w.dependson {
                t.deps.push(dep);
            }
            if t.first == usize::MAX {
                t.first = i;
            }
        }
        let mut warns: HashMap<NodeId, bool> = HashMap::new();
        fn check_warn(
            x: NodeId,
            tally: &HashMap<NodeId, Tally>,
            warns: &mut HashMap<NodeId, bool>,
            visiting: &mut HashSet<NodeId>,
        ) -> bool {
            if let Some(&res) = warns.get(&x) {
                return res;
            }
            if !visiting.insert(x) {
                return false;
            }
            let res = match tally.get(&x) {
                Some(t) if !t.needed && t.first != usize::MAX => t
                    .deps
                    .iter()
                    .all(|&d| !check_warn(d, tally, warns, visiting)),
                _ => false,
            };
            visiting.remove(&x);
            warns.insert(x, res);
            res
        }
        let mut visiting = HashSet::new();
        let mut out = Vec::new();
        for (&x, t) in &tally {
            if check_warn(x, &tally, &mut warns, &mut visiting) {
                out.push(t.first);
            }
        }
        out.sort_by_key(|&i| {
            let cast_id = self.castverdicts[i].cast.unwrap();
            let l = self.ast.nodes[cast_id].line;
            (l.file_idx, l.line, i)
        });
        for i in out {
            self.ast.warn(self.castverdicts[i].diag.clone());
        }
    }
}
