use std::fmt::Write;

use crate::ast::*;
use crate::codegen::state::*;

fn indent(out: &mut String, n: usize) {
    out.extend(std::iter::repeat_n(' ', n));
}

struct TopCtx<'a>(&'a [String], &'a [String], &'a [LenSlot], &'a [String]);

impl<'a> TopCtx<'a> {
    fn store(&self, out: &mut String, ind: usize, k: usize) {
        indent(out, ind);
        let _ = writeln!(out, "{}->top = {};", self.0[k], self.1[k]);
        for (j, sl) in self.2.iter().enumerate() {
            if sl.stk == k as i32 && !self.3[j].is_empty() {
                indent(out, ind);
                let _ = writeln!(out, "{} = {};", sl.lenlv, self.3[j]);
            }
        }
    }

    fn load(&self, out: &mut String, ind: usize, k: usize) {
        indent(out, ind);
        let _ = writeln!(out, "{} = {}->top;", self.1[k], self.0[k]);
        for (j, sl) in self.2.iter().enumerate() {
            if sl.stk == k as i32 && !self.3[j].is_empty() {
                indent(out, ind);
                let _ = writeln!(out, "{} = {};", self.3[j], sl.lenlv);
            }
        }
    }
}

impl<'a> CodeGen<'a> {
    pub fn cacheable_stk(&self, stk: &str) -> bool {
        if !self.cachetops {
            return false;
        }
        if stk.starts_with("GS(") {
            return self.topown;
        }
        if self.gstkexprs.contains(stk) {
            return self.topglob;
        }
        if self.reftops && self.refstkexprs.contains(stk) {
            return true;
        }
        if self.topcap && self.capstkexprs.contains(stk) {
            return true;
        }
        self.topdst
            && stk.starts_with("gs_dst")
            && stk.len() > 6
            && stk[6..].chars().all(|c| c.is_ascii_digit())
    }

    pub fn top_idx(&mut self, stk: &str) -> i32 {
        self.toporder
            .iter()
            .position(|s| s == stk)
            .map(|i| i as i32)
            .unwrap_or_else(|| {
                self.toporder.push(stk.to_string());
                (self.toporder.len() - 1) as i32
            })
    }

    pub fn in_cons_of(&self, stk: &str) -> bool {
        self.loopstack
            .iter()
            .any(|&id| self.loopcons.get(id as usize).is_some_and(|s| s == stk))
    }

    pub fn top(&mut self, stk: &str) -> String {
        if !self.markers || (!self.cacheable_stk(stk) && !self.in_cons_of(stk)) {
            format!("{stk}->top")
        } else {
            let idx = self.top_idx(stk);
            format!("{TOPMARK}{idx}@@")
        }
    }

    pub fn top_w(&mut self, stk: &str) -> String {
        if self.cacheable_stk(stk) {
            let (mut loop_id, mut block_id) = (-1, -1);
            for &id in self.loopstack.iter().rev() {
                if loop_id >= 0 {
                    break;
                }
                match self.loopcons.get(id as usize).map(|s| s.as_str()) {
                    Some("") => loop_id = id,
                    Some(BLOCKREGION) if block_id < 0 => block_id = id,
                    _ => {}
                }
            }
            let top_id = self.top_idx(stk);
            let chosen = if loop_id >= 0 { loop_id } else { block_id };
            self.growth.push(TopRegion {
                stk: top_id,
                r#loop: chosen,
            });
        } else if self.markers {
            for &id in self.loopstack.iter().rev() {
                if self.loopcons.get(id as usize).is_some_and(|s| s == stk) {
                    let top_id = self.top_idx(stk);
                    self.growth.push(TopRegion {
                        stk: top_id,
                        r#loop: id,
                    });
                    break;
                }
            }
        }
        self.top(stk)
    }

    pub fn open_region(&mut self, cons: &str) -> i32 {
        let id = self.loopparent.len() as i32;
        self.loopparent
            .push(self.loopstack.last().copied().unwrap_or(-1));
        self.loopcons.push(cons.to_string());
        self.loopstack.push(id);
        self.l(format!("{LOOPMARK}b{id}"));
        id
    }

    pub fn mark_loop_begin(&mut self) -> i32 {
        if self.markers {
            self.open_region("")
        } else {
            -1
        }
    }

    pub fn mark_block_begin(&mut self) -> i32 {
        if self.markers {
            self.open_region(BLOCKREGION)
        } else {
            -1
        }
    }

    pub fn mark_loop_end(&mut self, id: i32) {
        if id >= 0 {
            assert_eq!(self.loopstack.pop(), Some(id));
            self.l(format!("{LOOPMARK}e{id}"));
        }
    }

    pub fn mark_cons_begin(&mut self, stk: &str) -> i32 {
        if self.markers && !self.cacheable_stk(stk) && !self.in_cons_of(stk) {
            self.open_region(stk)
        } else {
            -1
        }
    }

    pub fn plan_top_caches(&mut self) -> TopCachePlan {
        let mut plan = TopCachePlan {
            regions: Vec::new(),
            fnlocals: vec![String::new(); self.toporder.len()],
            fnlens: String::new(),
        };
        let mut fnwide = vec![false; self.toporder.len()];
        for g in &self.growth {
            if g.r#loop < 0 {
                if let Some(w) = fnwide.get_mut(g.stk as usize) {
                    *w = true;
                }
            } else if !plan.is_region(g.stk, g.r#loop) {
                plan.regions.push(*g);
            }
        }
        let mut i = 0;
        while i < plan.regions.len() {
            let r = plan.regions[i];
            let mut drop = fnwide.get(r.stk as usize).copied().unwrap_or(false);
            let mut p = self
                .loopparent
                .get(r.r#loop as usize)
                .copied()
                .unwrap_or(-1);
            while !drop && p >= 0 {
                drop = plan.is_region(r.stk, p);
                p = self.loopparent.get(p as usize).copied().unwrap_or(-1);
            }
            if !drop {
                i += 1;
            } else {
                plan.regions.remove(i);
            }
        }
        for (i, &w) in fnwide.iter().enumerate() {
            if w {
                plan.fnlocals[i] = self.t();
            }
        }
        plan
    }

    pub fn line_is(s: &str, pfx: &str) -> bool {
        s.starts_with(pfx)
    }

    pub fn goto_target(line: &str) -> &str {
        line.split_once("goto ")
            .and_then(|(_, rest)| rest.split_once(';'))
            .map(|(target, _)| target)
            .unwrap_or("")
    }

    pub fn label_here(line: &str) -> &str {
        if line.len() >= 3 && line.ends_with(":;") {
            let name = &line[..line.len() - 2];
            if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return name;
            }
        }
        ""
    }

    pub fn next_line<'b>(b: &'b str, i: &mut usize, ind0: &mut usize) -> &'b str {
        let cur = *i;
        let (line, next_i) = if let Some(pos) = b[cur..].find('\n') {
            let eol = cur + pos;
            (&b[cur..eol], eol + 1)
        } else {
            (&b[cur..], b.len() + 1)
        };
        *i = next_i;
        let n = line.find(|c: char| c != ' ').unwrap_or(line.len());
        *ind0 = n;
        &line[n..]
    }

    pub fn note_len(&mut self, stk: &str, lenlv: &str, component: &str) {
        let mut root = component.to_string();
        if !self.cacheable_stk(stk)
            || (root.is_empty()
                && !Self::len_root(lenlv).is_some_and(|r| {
                    root = r;
                    true
                }))
        {
            return;
        }
        let k = self.top_idx(stk);
        if !self.lenslots.iter().any(|s| s.stk == k && s.lenlv == lenlv) {
            self.lenslots.push(LenSlot {
                stk: k,
                lenlv: lenlv.to_string(),
                root,
            });
        }
    }

    pub fn len_root(lenlv: &str) -> Option<String> {
        let is_id = |s: &str| {
            !s.is_empty()
                && !s.starts_with(|c: char| c.is_ascii_digit())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        let n = lenlv.len();
        if lenlv.ends_with(".hdr->len") && n > 9 && is_id(&lenlv[..n - 9]) {
            return Some(lenlv[..n - 5].to_string());
        }
        if lenlv.starts_with("GS_GL->")
            && lenlv.ends_with(".len")
            && n > 11
            && is_id(&lenlv[7..n - 4])
        {
            return Some(lenlv[..n - 4].to_string());
        }
        if lenlv.starts_with("(*") && lenlv.ends_with(").len") && n > 7 && is_id(&lenlv[2..n - 5]) {
            return Some(lenlv[..n - 4].to_string());
        }
        None
    }

    pub fn expand_top_markers(&mut self, b: &str, plan: &mut TopCachePlan) -> String {
        if !self.markers {
            return b.to_string();
        }
        let mut lenok = vec![true; self.lenslots.len()];
        loop {
            let mut clean = true;
            let out = self.expand_top_markers1(b, plan, &mut lenok, &mut clean);
            if clean {
                return out;
            }
        }
    }

    pub fn expand_top_markers1(
        &mut self,
        b: &str,
        plan: &mut TopCachePlan,
        lenok: &mut [bool],
        clean: &mut bool,
    ) -> String {
        let mut loopbeg = vec![0; self.loopparent.len()];
        let mut loopend = vec![0; self.loopparent.len()];
        let mut lbname: Vec<String> = Vec::new();
        let mut lbline: Vec<i32> = Vec::new();
        let (mut i, mut ind0, mut ln) = (0, 0, 0);
        while i < b.len() {
            let rest = Self::next_line(b, &mut i, &mut ind0);
            if Self::line_is(rest, LOOPMARK) {
                let t = &rest[LOOPMARK.len()..];
                if let Ok(id) = t[1..].parse::<usize>()
                    && id < loopbeg.len()
                {
                    if t.starts_with('b') {
                        loopbeg[id] = ln;
                    } else {
                        loopend[id] = ln;
                    }
                }
            } else {
                let lb = Self::label_here(rest);
                if !lb.is_empty() {
                    lbname.push(lb.to_string());
                    lbline.push(ln);
                }
            }
            ln += 1;
        }

        let mut active = plan.fnlocals.clone();
        let mut open: Vec<i32> = Vec::new();
        let mut lenlocal = vec![String::new(); self.lenslots.len()];
        let mut synced = vec![false; self.toporder.len()];
        plan.fnlens.clear();
        for j in 0..self.lenslots.len() {
            let stk_idx = self.lenslots[j].stk as usize;
            if lenok[j] && !plan.fnlocals.get(stk_idx).is_none_or(|s| s.is_empty()) {
                lenlocal[j] = self.t();
                let _ = writeln!(
                    plan.fnlens,
                    "    int64_t {} = {};",
                    lenlocal[j], self.lenslots[j].lenlv
                );
            }
        }

        let isid = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let occurs = |s: &str, at: usize, w: &str| -> bool {
            if !s[at..].starts_with(w) {
                return false;
            }
            if at > 0
                && w.starts_with(isid)
                && s[..at].ends_with(|c| isid(c) || c == '.' || c == '>')
            {
                return false;
            }
            let e = at + w.len();
            !(e < s.len() && w.ends_with(isid) && s[e..].starts_with(isid))
        };

        let mut out = String::new();
        let (mut i, mut ind0) = (0, 0);
        while i < b.len() {
            let rest = Self::next_line(b, &mut i, &mut ind0);
            if Self::line_is(rest, LOOPMARK) {
                let t = &rest[LOOPMARK.len()..];
                let beg = t.starts_with('b');
                let id: i32 = t[1..].parse().unwrap_or(0);
                if beg {
                    open.push(id);
                } else {
                    open.pop();
                }
                for k in 0..self.toporder.len() {
                    if !plan.is_region(k as i32, id) {
                        continue;
                    }
                    if beg {
                        active[k] = self.t();
                        indent(&mut out, ind0);
                        let _ =
                            writeln!(out, "uint8_t *{} = {}->top;", active[k], self.toporder[k]);
                        for j in 0..self.lenslots.len() {
                            if self.lenslots[j].stk == k as i32 && lenok[j] {
                                lenlocal[j] = self.t();
                                indent(&mut out, ind0);
                                let _ = writeln!(
                                    out,
                                    "int64_t {} = {};",
                                    lenlocal[j], self.lenslots[j].lenlv
                                );
                            }
                        }
                        synced[k] = false;
                    } else {
                        TopCtx(&self.toporder, &active, &self.lenslots, &lenlocal)
                            .store(&mut out, ind0, k);
                        active[k].clear();
                        for (j, sl) in self.lenslots.iter().enumerate() {
                            if sl.stk == k as i32 {
                                lenlocal[j].clear();
                            }
                        }
                    }
                }
                continue;
            }

            let isflush = Self::line_is(rest, FLUSHMARK);
            if isflush || Self::line_is(rest, RELOADMARK) {
                let pfx_len = if isflush {
                    FLUSHMARK.len()
                } else {
                    RELOADMARK.len()
                };
                let reach = &rest[pfx_len..];
                let ctx = TopCtx(&self.toporder, &active, &self.lenslots, &lenlocal);
                for k in 0..self.toporder.len() {
                    if active[k].is_empty() {
                        continue;
                    }
                    if reach != "*"
                        && self.cacheable_stk(&self.toporder[k])
                        && !reach.contains(&self.toporder[k])
                    {
                        continue;
                    }
                    if isflush {
                        ctx.store(&mut out, ind0, k);
                    } else {
                        ctx.load(&mut out, ind0, k);
                    }
                    synced[k] = isflush;
                }
                continue;
            }

            let tgt = Self::goto_target(rest);
            if !tgt.is_empty() {
                let at = lbname
                    .iter()
                    .position(|name| name == tgt)
                    .map(|idx| lbline[idx])
                    .unwrap_or(-1);
                let ctx = TopCtx(&self.toporder, &active, &self.lenslots, &lenlocal);
                for (k, act) in active.iter().enumerate().take(self.toporder.len()) {
                    if act.is_empty() || !plan.fnlocals[k].is_empty() {
                        continue;
                    }
                    let reg = open
                        .iter()
                        .copied()
                        .rfind(|&id| plan.is_region(k as i32, id))
                        .unwrap_or(-1);
                    if reg >= 0 && at > loopbeg[reg as usize] && at < loopend[reg as usize] {
                        continue;
                    }
                    ctx.store(&mut out, ind0, k);
                }
            }

            let mut line = String::new();
            let mut p = 0;
            while let Some(m_rel) = rest[p..].find(TOPMARK) {
                let m = p + m_rel;
                line.push_str(&rest[p..m]);
                let ds = m + TOPMARK.len();
                let Some(e_rel) = rest[ds..].find("@@") else {
                    p = m;
                    break;
                };
                let k: usize = rest[ds..ds + e_rel].parse().unwrap();
                if active[k].is_empty() {
                    let _ = write!(line, "{}->top", self.toporder[k]);
                } else {
                    line.push_str(&active[k]);
                }
                p = ds + e_rel + 2;
            }
            line.push_str(&rest[p..]);

            for j in 0..self.lenslots.len() {
                if lenlocal[j].is_empty() {
                    continue;
                }
                let sl = &self.lenslots[j];
                let member = &sl.lenlv[sl.root.len()..sl.lenlv.len() - 3];
                let mut nl = String::new();
                let mut p = 0;
                while p < line.len() {
                    if !occurs(&line, p, &sl.root) {
                        let ch = line[p..].chars().next().unwrap();
                        nl.push(ch);
                        p += ch.len_utf8();
                    } else if occurs(&line, p, &sl.lenlv) {
                        nl.push_str(&lenlocal[j]);
                        p += sl.lenlv.len();
                    } else {
                        let after = p + sl.root.len();
                        let base = format!("{member}base");
                        let isbase = line[after..].starts_with(&base)
                            && !line[after + base.len()..].starts_with(isid);
                        if !isbase && !synced[sl.stk as usize] {
                            lenok[j] = false;
                            *clean = false;
                        }
                        nl.push_str(&sl.root);
                        p = after;
                    }
                }
                line = nl;
            }

            indent(&mut out, ind0);
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    pub fn push_sc(&mut self, kind: i32) {
        self.cscopes.push(CScope {
            kind,
            stkbase: self.stknext,
            ..Default::default()
        });
    }

    pub fn emit_restores(&mut self, s: &CScope) {
        if s.defers.is_empty() {
            for i in (0..s.saves.len()).rev() {
                if self.returning && self.nrvo_bases.contains(&s.saves[i].1) {
                    continue;
                }
                let top_expr = self.top(&s.saves[i].0);
                self.l(format!("{top_expr} = {};", s.saves[i].1));
            }
            return;
        }
        let (saves, defers) = (s.saves.clone(), s.defers.clone());
        let mut di = defers.len() as i32 - 1;
        for k in (0..=saves.len()).rev() {
            while di >= 0 && defers[di as usize].0 == k {
                let d = defers[di as usize].1;
                if !self.defers_done.contains(&d) {
                    let done = self.defers_done.len();
                    self.defers_done
                        .extend(defers[di as usize..].iter().map(|x| x.1));
                    self.emit_defer_body(d);
                    self.defers_done.truncate(done);
                }
                di -= 1;
            }
            if k > 0 && !(self.returning && self.nrvo_bases.contains(&saves[k - 1].1)) {
                let top_expr = self.top(&saves[k - 1].0);
                self.l(format!("{top_expr} = {};", saves[k - 1].1));
            }
        }
        assert!(di < 0);
    }

    pub fn register_defer(&mut self, d: NodeId) {
        let s = self
            .cscopes
            .iter_mut()
            .rev()
            .find(|s| s.kind != SC_STMT)
            .expect("register_defer with no active non-statement scope");
        let saves_len = s.saves.len();
        s.defers.push((saves_len, d));
    }

    pub fn emit_defer_body(&mut self, d: NodeId) {
        if let Some(restore) = self.poolrestores.get(&d) {
            let restore = restore.clone();
            self.l(restore);
            return;
        }
        let body = match self.ast.nodes[d].kind {
            NodeKind::Defer(b) => b,
            _ => d,
        };
        let tj = self.termjump;
        let (stmts, tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (Vec::new(), Some(body)),
        };
        let saved = (self.vnames.clone(), self.vstk.clone());
        self.push_sc(SC_PLAIN);
        self.l("{");
        self.ind += 1;
        for st in stmts {
            self.gen_stmt(st);
        }
        if let Some(tail) = tail {
            self.gen_stmt(tail);
        }
        self.pop_sc();
        self.ind -= 1;
        self.l("}");
        (self.vnames, self.vstk, self.termjump) = (saved.0, saved.1, tj);
    }

    pub fn pop_sc(&mut self) {
        let s = self.cscopes.pop().expect("pop_sc with empty cscopes");
        self.emit_restores(&s);
        self.stknext = s.stkbase;
    }

    pub fn emit_exit_restores(&mut self, to: i32) {
        for i in (to as usize..self.cscopes.len()).rev() {
            let s = self.cscopes[i].clone();
            self.emit_restores(&s);
        }
    }

    pub fn alloc_stk(&mut self, forlocal: bool) -> String {
        let k = self.stknext;
        self.stkfrozen.remove(&k);
        self.stknext += 1;
        self.stkmax = self.stkmax.max(self.stknext);
        self.keep_stk(forlocal);
        self.sp_idx(k)
    }

    /// A stack for an immutable local: one already holding only finished
    /// immutable values (nothing grows there any more) is shared, else a
    /// fresh one. The stack stays out of `stkfrozen`, and so unshared, while
    /// the local is built; the caller freezes it via `stkpending` after.
    pub fn alloc_stk_frozen(&mut self, forlocal: bool) -> String {
        if let Some(k) = (0..self.stknext).find(|k| self.stkfrozen.contains(k)) {
            self.stkfrozen.remove(&k);
            self.stkpending = Some(k);
            return self.sp_idx(k);
        }
        self.stkpending = Some(self.stknext);
        self.alloc_stk(forlocal)
    }

    fn keep_stk(&mut self, forlocal: bool) {
        if forlocal {
            for s in self
                .cscopes
                .iter_mut()
                .rev()
                .take_while(|s| s.kind == SC_STMT)
            {
                s.stkbase = s.stkbase.max(self.stknext);
            }
        }
    }

    pub fn save_base(&mut self, forlocal: bool, stk: &str, basevar: &str) {
        let s = self
            .cscopes
            .iter_mut()
            .rev()
            .find(|s| !forlocal || s.kind != SC_STMT)
            .expect("save_base without matching scope");
        s.saves.push((stk.to_string(), basevar.to_string()));
    }

    pub fn pool_base(&mut self, pool: VarDefId) -> String {
        // (A borrowed pool's base is where its region binds it, read there.)
        if self.curspec.is_none() || self.gpoolrefs.contains_key(&pool) {
            return format!("{}.base", self.gnames[&pool]);
        }
        if let Some((_, name)) = self.poolbases.iter().find(|(p, _)| *p == pool) {
            return name.clone();
        }
        let vd = &self.ast.vardefs[pool];
        let stem = match vd.component_owner {
            Some(o) => format!(
                "{}_{}",
                Self::sanitize(&self.ast.vardefs[o].name),
                vd.component_field
            ),
            None => Self::sanitize(&vd.name),
        };
        let name = self.unique2(&format!("gs_pb_{stem}"));
        self.poolbases.push((pool, name.clone()));
        name
    }

    pub fn pool_base_or(&mut self, vd: Option<VarDefId>, hdrbase: &str) -> String {
        vd.filter(|v| self.poolglobals.contains(v))
            .map_or_else(|| hdrbase.to_string(), |v| self.pool_base(v))
    }

    pub fn local_name(&mut self, vd: VarDefId) -> String {
        assert!(!self.ast.vardefs[vd].is_global);
        if let Some(name) = self.vnames.get(&vd) {
            return name.clone();
        }
        let stem = match self.ast.vardefs[vd].component_owner {
            Some(o) => format!(
                "gs_component_{}_{}",
                Self::sanitize(&self.ast.vardefs[o].name),
                self.ast.vardefs[vd].component_field
            ),
            None => Self::sanitize(&self.ast.vardefs[vd].name),
        };
        let name = self.unique2(&stem);
        self.vnames.insert(vd, name.clone());
        name
    }

    pub fn v_name(&mut self, vd: VarDefId) -> String {
        self.vnames
            .get(&vd)
            .or_else(|| self.gnames.get(&vd))
            .cloned()
            .expect("v_name not found in vnames or gnames")
    }

    pub fn unique2(&mut self, base: &str) -> String {
        let mut name = base.to_string();
        if self.fnused.contains(&name) || self.used.contains(&name) {
            let next = self.fnnextsuffix.entry(base.to_string()).or_insert(2);
            while self.fnused.contains(&name) || self.used.contains(&name) {
                name = format!("{base}_{next}");
                *next += 1;
            }
        }
        self.fnused.insert(name.clone());
        // Unlike fnused, this survives reset_fn_state: typedefs generated
        // later are placed before all bodies in the final translation unit.
        self.localused.insert(name.clone());
        name
    }
}
