use super::diag_subst::names_generic;
use super::state::*;
use crate::ast::*;

impl<'a> TypeCheck<'a> {
    pub fn match_candidates(
        &mut self,
        c: NodeId,
        cands_env: (&[FnId], &[Option<FnSpecId>]),
        argvals: &mut [Val],
        matches: (&mut Vec<MatchInfo>, &mut Vec<MatchInfo>),
        mut failures: Option<&mut String>,
        name: &str,
    ) {
        let (cands, envs) = cands_env;
        let (tied, converting) = matches;
        for (&sf, &env) in cands.iter().zip(envs) {
            let mut mi = MatchInfo {
                sf: Some(sf),
                env,
                ..Default::default()
            };
            let mut why = String::new();
            if !self.try_match(sf, c, argvals, &mut mi, &mut why, true) {
                if let Some(f) = &mut failures {
                    let where_str = self.where_line(self.ast.functions[sf].line);
                    f.push_str(&format!("\n  candidate {name} at {where_str}: {why}"));
                }
                continue;
            }
            if mi.tier == MatchInfo::INTTOFLOAT {
                converting.push(mi);
            } else if tied.is_empty() || mi.tier < tied[0].tier {
                *tied = vec![mi];
            } else if mi.tier == tied[0].tier {
                tied.push(mi);
            }
        }
    }

    pub fn contextual_float_call(
        &mut self,
        c: NodeId,
        cands_env: (&[FnId], &[Option<FnSpecId>]),
        args: (&[NodeId], &mut [Val]),
        best: &mut MatchInfo,
        expected: Option<TypeId>,
        name: &str,
    ) {
        let (cands, envs) = cands_env;
        let (argnodes, argvals) = args;
        let sf = best.sf.unwrap();
        if self.ast.functions[sf].is_extern || self.ast.functions[sf].rets.len() != 1 {
            return;
        }
        let ret_ty = self.ast.functions[sf].rets[0];
        let generic_name = match &self.ast.types[ret_ty].kind {
            TypeKind::Generic { name, .. } => name.clone(),
            _ => return,
        };
        let tyargs_len = match &self.ast.nodes[c].kind {
            NodeKind::Call { tyargs, .. } => tyargs.len(),
            _ => 0,
        };
        let mut own = false;
        for (i, g) in self.ast.functions[sf].generics.iter().enumerate() {
            if g.name == generic_name {
                if i < tyargs_len {
                    return;
                }
                own = true;
            }
        }
        if !own {
            return;
        }
        let mut bindings = best.bindings.clone();
        let mut floating = false;
        let narrow = self.ast.flt_types[0];
        for (n, t) in &mut bindings {
            if n == &generic_name {
                if !matches!(self.ast.types[*t].kind, TypeKind::PrimFloat { .. }) || self.is_f32(*t)
                {
                    return;
                }
                *t = narrow;
                floating = true;
            }
        }
        if !floating {
            return;
        }

        let mut trial = argvals.to_vec();
        let mut seen = false;
        for i in 0..self.ast.functions[sf].params.len() {
            let pt = self.ast.functions[sf].params[i].ty;
            let Some(pt) = pt else {
                continue;
            };
            if !names_generic(self.ast, pt, &generic_name) {
                continue;
            }
            if !matches!(self.ast.types[pt].kind, TypeKind::Generic { .. }) || i >= best.nwritten {
                return;
            }
            let av = &argvals[i];
            let integer = av.ty.is_some_and(|t| self.is_int_t(t))
                && (av.ck == ConstKind::Int || av.r#unsized || av.litint || av.flexint);
            if !self.lit_float(av) && !integer && !self.contextualfloats.contains(&argnodes[i]) {
                return;
            }
            trial[i] = Val {
                ty: Some(narrow),
                ..Default::default()
            };
            seen = true;
        }
        if !seen {
            return;
        }
        let (mut tied, mut converting) = (Vec::new(), Vec::new());
        self.match_candidates(
            c,
            (cands, envs),
            &mut trial,
            (&mut tied, &mut converting),
            None,
            name,
        );
        if tied.len() != 1
            || tied[0].sf != Some(sf)
            || tied[0].env != best.env
            || !self.bindings_eq(&tied[0].bindings, &bindings)
        {
            return;
        }
        self.contextualfloats.insert(c);
        if let Some(exp) = expected
            && self.is_f32(exp)
        {
            *best = tied[0].clone();
        }
    }

    pub fn same_match(&mut self, a: &MatchInfo, b: &MatchInfo) -> bool {
        if a.sf != b.sf
            || a.env != b.env
            || a.nwritten != b.nwritten
            || a.litparams != b.litparams
            || a.paramtypes.len() != b.paramtypes.len()
            || !self.bindings_eq(&a.bindings, &b.bindings)
        {
            return false;
        }
        for k in 0..a.paramtypes.len() {
            if !self.type_eq(a.paramtypes[k], b.paramtypes[k]) {
                return false;
            }
        }
        true
    }

    pub fn judge_call_casts<F: FnMut(&mut Self, &mut [Val]) -> bool>(
        &mut self,
        cands: &[FnId],
        best: &MatchInfo,
        argnodes: &[NodeId],
        argvals: &[Val],
        mut resolves: F,
    ) {
        let mut without = |tc: &mut Self, deleted: &[usize]| -> bool {
            let mut trial = argvals.to_vec();
            for &i in deleted {
                if let Some(a) = tc.castalts.get(&argnodes[i]) {
                    trial[i] = if a.pending {
                        a.alt.clone()
                    } else {
                        a.raw.clone()
                    };
                }
            }
            resolves(tc, &mut trial)
        };
        let sf = best.sf.unwrap();
        let mut joint = cands.len() > 1 || !best.bindings.is_empty();
        for p in &self.ast.functions[sf].params {
            joint = joint || p.ty.is_none() || self.has_generics(p.ty.unwrap());
        }

        let mut differing = Vec::new();
        let limit = best.nwritten.min(argnodes.len());
        for (i, &node) in argnodes.iter().enumerate().take(limit) {
            if self.casttyped.contains(&node) {
                differing.push(i);
            }
        }

        let together =
            !joint || differing.len() < 2 || (differing.len() == 2 && without(self, &differing));
        let pair = !together && differing.len() == 2;
        let later = pair && without(self, &[differing[1]]);

        for i in 0..limit {
            let Some(a) = self.castalts.get(&argnodes[i]).cloned() else {
                continue;
            };
            let mut ok = without(self, &[i]);
            if ok && self.casttyped.contains(&argnodes[i]) && !together {
                ok = pair && (i == differing[1] || !later);
            }
            if ok {
                let decayed = self.decay_ref(&argvals[i]);
                self.judge_cast_at(argnodes[i], Some(best.paramtypes[i]), &decayed);
            } else {
                self.cast_verdict(&a, "", None);
            }
        }
    }

    pub fn try_match(
        &mut self,
        sf: FnId,
        c: NodeId,
        argvals: &mut [Val],
        mi: &mut MatchInfo,
        why: &mut String,
        defaults: bool,
    ) -> bool {
        let p_count = self.ast.functions[sf].params.len();
        let n_count = argvals.len();
        let mut r_count = p_count;
        if defaults {
            r_count = 0;
            while r_count < p_count && self.ast.functions[sf].params[r_count].default_val.is_none()
            {
                r_count += 1;
            }
        }
        let mut k_count = n_count.min(p_count);
        while k_count > r_count && argvals[k_count - 1].ty == Some(self.fntype) {
            k_count -= 1;
        }
        if k_count < r_count {
            let at_least = if r_count < p_count { "at least " } else { "" };
            *why = format!("too few arguments: {k_count} given, {at_least}{r_count} needed");
            return false;
        }
        for av in &argvals[k_count..n_count] {
            if av.ty != Some(self.fntype) {
                *why = "too many arguments".to_string();
                return false;
            }
        }
        mi.nwritten = k_count;

        let tyargs = match &self.ast.nodes[c].kind {
            NodeKind::Call { tyargs, .. } => tyargs.clone(),
            _ => Vec::new(),
        };
        if tyargs.len() > self.ast.functions[sf].generics.len() {
            *why = "too many explicit type arguments".to_string();
            return false;
        }
        for (i, &t) in tyargs.iter().enumerate() {
            let g = &self.ast.functions[sf].generics[i];
            if g.braced {
                let gname = g.name.clone();
                let Some(fb) = self.fn_value_tyarg(t) else {
                    *why = format!(
                        "{gname} is a function-value parameter: its explicit argument names a function (§7.6)"
                    );
                    return false;
                };
                mi.fnvals.push((gname, fb));
                continue;
            }
            let st = self.subst(t);
            self.validate_type(st, self.ast.nodes[c].line, ValidPos::Local as i32);
            mi.bindings
                .push((self.ast.functions[sf].generics[i].name.clone(), st));
        }
        mi.paramtypes.resize(p_count, 0);

        let owngeneric = |tc: &Self, t: Option<TypeId>| -> bool {
            let Some(t) = t else {
                return false;
            };
            if let TypeKind::Generic { name, .. } = &tc.ast.types[t].kind {
                tc.ast.functions[sf]
                    .generics
                    .iter()
                    .any(|g| &g.name == name)
            } else {
                false
            }
        };
        let isliteral = |av: &Val| av.ck != ConstKind::None || av.r#unsized;
        let mut litbound = std::collections::HashSet::new();

        let saved_ownexclude = self
            .ownexclude
            .replace(self.ast.functions[sf].generics.clone());
        let saved_litrecord = std::mem::replace(&mut self.litrecord, false);

        let late = |tc: &Self, av: &Val| -> i32 {
            if av.emptyarr || av.isnull {
                return 3;
            }
            if av.litelems {
                let leaf = tc.array_leaf(av.ty.unwrap());
                return if matches!(tc.ast.types[leaf].kind, TypeKind::PrimFloat { .. }) {
                    1
                } else {
                    2
                };
            }
            if tc.lit_float(av) {
                1
            } else if isliteral(av) || av.litint || av.flexint {
                2
            } else {
                0
            }
        };

        let mut order = Vec::new();
        for k in 0..4 {
            for (i, av) in argvals.iter().enumerate().take(k_count) {
                if late(self, av) == k {
                    order.push(i);
                }
            }
        }

        let mut paramsok = true;
        for i in order {
            let p_is_var = self.ast.functions[sf].params[i].is_var;
            let p_ty = self.ast.functions[sf].params[i].ty;
            let is_extern = self.ast.functions[sf].is_extern;
            let mut unsized_flag = false;
            if isliteral(&argvals[i]) && !p_is_var && !is_extern {
                if let Some(pty) = p_ty {
                    if owngeneric(self, Some(pty)) {
                        let gname = match &self.ast.types[pty].kind {
                            TypeKind::Generic { name, .. } => name.clone(),
                            _ => unreachable!(),
                        };
                        let bound = mi.bindings.iter().any(|(n, _)| n == &gname);
                        unsized_flag = !bound || litbound.contains(&gname);
                        if unsized_flag {
                            litbound.insert(gname);
                        }
                    }
                } else {
                    unsized_flag = true;
                }
            }
            if unsized_flag {
                mi.litparams.push(i);
            }
            if p_ty.is_none() {
                if argvals[i].ty == Some(self.fntype) {
                    *why =
                        "function values bind to generic parameters, not untyped ones".to_string();
                    paramsok = false;
                    break;
                }
                let nt = self.natural_type(&argvals[i]);
                if nt.is_none() {
                    *why = format!("cannot infer a type for argument {}", i + 1);
                    paramsok = false;
                    break;
                }
                mi.paramtypes[i] = nt.unwrap();
                mi.tier = mi.tier.max(1);
                continue;
            }
            let ct = self.unify_arg(
                p_ty.unwrap(),
                &mut argvals[i],
                &mut mi.bindings,
                &mut mi.tier,
                Some(sf),
            );
            if ct.is_none() {
                let st = self.subst_own(p_ty.unwrap(), &mut mi.bindings);
                let at = if matches!(self.ast.types[st].kind, TypeKind::Ref { .. }) {
                    self.storage_type(&argvals[i])
                } else {
                    argvals[i].ty
                }
                .unwrap();
                let (at_str, pt_str) = (self.type_str(at), self.type_str(p_ty.unwrap()));
                *why = format!("argument {}: cannot pass {at_str} as {pt_str}", i + 1);
                // A [] takes its elements from the parameter's type (§4.2):
                // when that names a type variable nothing bound, nothing
                // decides it (§7.7).
                let undecided = self.ast.functions[sf]
                    .generics
                    .iter()
                    .map(|g| g.name.clone())
                    .find(|g| {
                        !mi.bindings.iter().any(|(n, _)| n == g) && names_generic(self.ast, st, g)
                    });
                if argvals[i].emptyarr
                    && matches!(
                        self.ast.types[st].kind,
                        TypeKind::Array { .. } | TypeKind::Slice { .. }
                    )
                    && let Some(g) = undecided
                {
                    let fname = &self.ast.functions[sf].name;
                    *why =
                        format!("cannot infer type argument {g} of {fname} (use explicit <...>)");
                }
                let mut litwhy = String::new();
                let mut tofloat = false;
                if argvals[i].litelems
                    && !self
                        .lit_elems_at(&argvals[i], st, &mut tofloat, Some(&mut litwhy))
                        .is_some()
                    && !litwhy.is_empty()
                {
                    why.push_str(&format!(": {litwhy}"));
                }
                paramsok = false;
                break;
            }
            mi.paramtypes[i] = ct.unwrap();
        }

        self.ownexclude = saved_ownexclude;
        self.litrecord = saved_litrecord;
        if !paramsok {
            return false;
        }

        // A parameter neither written nor inferred takes its type from the
        // call's position where that supplies an expected type, and its
        // default anywhere else (language §7.1), when the default names no
        // other parameter.
        let generics = self.ast.functions[sf].generics.clone();
        let ret = match self.ast.functions[sf].rets[..] {
            [r] => Some(r),
            _ => None,
        };
        for g in &generics {
            if let Some(d) = g.default
                && !mi.bindings.iter().any(|(n, _)| n == &g.name)
                && !generics.iter().any(|o| names_generic(self.ast, d, &o.name))
            {
                let mut trial = mi.bindings.clone();
                let placed = match (ret, self.callresulttype) {
                    (Some(r), Some(exp))
                        if names_generic(self.ast, r, &g.name)
                            && self.bind_types(r, exp, &mut trial) =>
                    {
                        trial.iter().find(|(n, _)| n == &g.name).map(|&(_, t)| t)
                    }
                    _ => None,
                };
                if placed.is_none() && ret.is_some_and(|r| names_generic(self.ast, r, &g.name)) {
                    self.defaulted_calls.insert(c);
                }
                mi.bindings.push((g.name.clone(), placed.unwrap_or(d)));
            }
        }
        let mut unbound = Vec::new();
        for g in &self.ast.functions[sf].generics {
            if !mi.bindings.iter().any(|(n, _)| n == &g.name)
                && !mi.fnvals.iter().any(|(n, _)| n == &g.name)
            {
                unbound.push(g.name.clone());
            }
        }

        let undecided = |tc: &Self, g: &str, why: &mut String| -> bool {
            for i in k_count..p_count {
                let pty = tc.ast.functions[sf].params[i].ty;
                if let Some(pty) = pty
                    && names_generic(tc.ast, pty, g)
                {
                    let pname = &tc.ast.functions[sf].params[i].name;
                    *why = format!(
                        "cannot infer {g}, which the default of parameter {pname} does not decide (use explicit <...>)"
                    );
                    return true;
                }
            }
            false
        };

        let trailing_len = match &self.ast.nodes[c].kind {
            NodeKind::Call { trailing, .. } if trailing.is_some() => 1,
            _ => 0,
        };
        let need = (n_count - k_count) + trailing_len;
        if unbound.len() != need {
            if need == 0 {
                for g in &unbound {
                    if undecided(self, g, why) {
                        return false;
                    }
                }
            }
            *why = if need > 0 {
                format!(
                    "{need} function value(s) for {} unbound generic parameter(s)",
                    unbound.len()
                )
            } else {
                // Nothing passed decides it (§7.7).
                let fname = &self.ast.functions[sf].name;
                let g = unbound.first().map_or("", |g| g.as_str());
                format!("cannot infer type argument {g} of {fname} (use explicit <...>)")
            };
            return false;
        }

        for (k, gname) in unbound.iter().enumerate().take(n_count - k_count) {
            mi.fnvals.push((
                gname.clone(),
                argvals[k_count + k].fnv.clone().unwrap_or_default(),
            ));
        }
        if let NodeKind::Call {
            trailing: Some(trailing),
            ..
        } = self.ast.nodes[c].kind
        {
            let fb = FnValBind {
                fv: Some(trailing),
                env: self.frames.last().and_then(|f| f.lexspec),
                ..Default::default()
            };
            mi.fnvals.push((unbound.last().unwrap().clone(), fb));
        }

        for i in k_count..p_count {
            let p_ty = self.ast.functions[sf].params[i].ty.unwrap();
            let saved_ex = self
                .ownexclude
                .replace(self.ast.functions[sf].generics.clone());
            let pt = self.subst(p_ty);
            self.ownexclude = saved_ex;
            let subst_pt = self.subst_own(pt, &mut mi.bindings);
            let ct = self.decl_type(p_ty, subst_pt);
            if self.has_generics(ct) {
                for g in &unbound {
                    if undecided(self, g, why) {
                        return false;
                    }
                }
                let pname = &self.ast.functions[sf].params[i].name;
                *why = format!(
                    "cannot infer the type of parameter {pname}, which its default does not decide (use explicit <...>)"
                );
                return false;
            }
            mi.paramtypes[i] = ct;
        }
        true
    }

    /// An explicit generic argument naming a function, not a type, binds
    /// a function-value parameter to it; the name resolves where written,
    /// so nested functions and qualified names count (language §7.6).
    fn fn_value_tyarg(&mut self, t: TypeId) -> Option<FnValBind> {
        let TypeKind::Generic { name, ns, args, .. } = &self.ast.types[t].kind else {
            return None;
        };
        if !args.is_empty() || self.ast.types[t].cq {
            return None;
        }
        let (name, ns) = (name.clone(), ns.clone());
        // A qualified name (`::h`) skips the scopes around the call (§11.1).
        if ns.is_empty() && !split_name(&name, &ns).2 {
            let mut fb = None;
            if self.lookup_type_param(&name, &mut fb).is_some() {
                return None;
            }
            if fb.is_some() {
                return fb;
            }
            // A name means its innermost declaration (§11.1).
            if self.lookup_var(&name, "", None).is_some() {
                let l = self.ast.types[t].line;
                self.error_line(l, format!("{name} is a value, not a function (§7.6)"));
            }
            let mut env = None;
            let fns = self.lookup_local_fns(&name, &mut env);
            if !fns.is_empty() {
                return Some(self.local_fn_value(&fns, env));
            }
        }
        let std = self.std_here();
        let cands = self.ast.lookup_functions_in(&name, &ns, std).to_vec();
        if cands.is_empty() {
            return None;
        }
        Some(FnValBind {
            named: Some(cands[0]),
            set: if cands.len() > 1 { cands } else { Vec::new() },
            ..Default::default()
        })
    }
}
