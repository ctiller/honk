use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ast::*;
use crate::diag::Line;
use crate::token::IntStorage;

use super::state::*;

pub fn fmt_size(mut bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut u = 0;
    while u < 4 && bytes != 0 && bytes.is_multiple_of(1024) {
        bytes /= 1024;
        u += 1;
    }
    format!("{bytes} {}", UNITS[u])
}

impl<'a> CodeGen<'a> {
    pub fn bound_stacks(&mut self) {
        struct Tarjan {
            index: HashMap<Option<FnSpecId>, i32>,
            low: HashMap<Option<FnSpecId>, i32>,
            stack: Vec<Option<FnSpecId>>,
            onstack: HashSet<Option<FnSpecId>>,
            next: i32,
        }
        let mut tj = Tarjan {
            index: HashMap::new(),
            low: HashMap::new(),
            stack: Vec::new(),
            onstack: HashSet::new(),
            next: 0,
        };

        fn visit(cg: &mut CodeGen<'_>, v: Option<FnSpecId>, tj: &mut Tarjan) {
            let cur_idx = tj.next;
            tj.next += 1;
            tj.index.insert(v, cur_idx);
            tj.low.insert(v, cur_idx);
            tj.stack.push(v);
            tj.onstack.insert(v);
            if let Some(calls) = cg.stackcalls.get(&v).cloned() {
                for c in calls {
                    let w = c.callee;
                    if !tj.index.contains_key(&w) {
                        visit(cg, w, tj);
                        let lw = tj.low[&w];
                        let lv = tj.low.get_mut(&v).unwrap();
                        *lv = (*lv).min(lw);
                    } else if tj.onstack.contains(&w) {
                        let iw = tj.index[&w];
                        let lv = tj.low.get_mut(&v).unwrap();
                        *lv = (*lv).min(iw);
                    }
                }
            }
            if tj.low[&v] != tj.index[&v] {
                return;
            }
            let mut scc = Vec::new();
            while let Some(w) = tj.stack.pop() {
                tj.onstack.remove(&w);
                scc.push(w);
                if w == v {
                    break;
                }
            }
            let members: HashSet<Option<FnSpecId>> = scc.iter().copied().collect();
            let mut need: i64 = 0;
            for &m in &scc {
                need = need.max(cg.stackown.get(&m).copied().unwrap_or(0) as i64);
                let Some(calls) = cg.stackcalls.get(&m).cloned() else {
                    continue;
                };
                for c in calls {
                    if members.contains(&c.callee) {
                        if c.offset != 0 {
                            let m_name = m.map_or_else(
                                || "<init>".to_string(),
                                |sp| cg.ast.functions[cg.ast.fnspecs[sp].sf].name.clone(),
                            );
                            let c_name = c.callee.map_or_else(
                                || "<init>".to_string(),
                                |sp| cg.ast.functions[cg.ast.fnspecs[sp].sf].name.clone(),
                            );
                            cg.fail(
                                c.line,
                                format!(
                                    "internal: {m_name} holds {} data stack(s) across its call into the recursive cycle through {c_name} (§7.8)",
                                    c.offset
                                ),
                            );
                        }
                        continue;
                    }
                    let callee_need = cg.stackneed.get(&c.callee).copied().unwrap_or(0);
                    need = need.max(c.offset as i64 + callee_need);
                }
            }
            for m in scc {
                cg.stackneed.insert(m, need);
            }
        }

        let live = self.livespecs.clone();
        for sp in live {
            if !tj.index.contains_key(&Some(sp)) {
                visit(self, Some(sp), &mut tj);
            }
        }
        if !tj.index.contains_key(&None) {
            visit(self, None, &mut tj);
        }
    }

    pub fn program_stacks(&self, roots: &[FnSpecId]) -> i64 {
        let mut n = self.stackneed.get(&None).copied().unwrap_or(0);
        for &r in roots {
            n = n.max(self.stackneed.get(&Some(r)).copied().unwrap_or(0));
        }
        n
    }

    pub fn main_roots(&self) -> Vec<FnSpecId> {
        let mut roots = Vec::new();
        if let Some(mainsf) = self.ast.main_function() {
            let specs = &self.ast.functions[mainsf].specs;
            if !specs.is_empty() && self.sinfo.contains_key(&specs[0]) {
                roots.push(specs[0]);
            }
        }
        for sf in &self.ast.functions {
            if sf.is_export && sf.specs.len() == 1 && self.sinfo.contains_key(&sf.specs[0]) {
                roots.push(sf.specs[0]);
            }
        }
        roots
    }

    pub fn worker_entries(&self) -> Vec<(String, FnSpecId)> {
        let mut workers: Vec<(String, FnSpecId)> = self
            .thunks
            .keys()
            .map(|&sp| {
                (
                    self.ast.functions[self.ast.fnspecs[sp].sf].qname.clone(),
                    sp,
                )
            })
            .collect();
        workers.sort();
        workers
    }

    pub fn check_stack_limit(&self, what: &str, stacks: i64, ln: Line) {
        if self.maxstacks > 0 && stacks > self.maxstacks {
            self.fail(
                ln,
                format!(
                    "{what} needs {stacks} data stacks at once, more than GS_MAX_STACKS ({}) allows; `honk0 --stacks` shows each function's share",
                    self.maxstacks
                ),
            );
        }
    }

    pub fn stack_report_str(&self, cfg: &StackConfig) -> String {
        let mut out = String::new();
        let per = cfg.reserve + cfg.gap;
        let total = cfg.budget.checked_div(per).unwrap_or(0);
        let _ = writeln!(
            out,
            "data stacks: {} reserved per stack, {} guard gap, {} budget: {} regions, GS_MAX_STACKS {}",
            fmt_size(cfg.reserve),
            fmt_size(cfg.gap),
            fmt_size(cfg.budget),
            total,
            cfg.maxstacks
        );
        let mut describe = |what: &str, stacks: i64, regions: i32, extra: &str| -> i64 {
            let sum = stacks + regions as i64;
            let _ = writeln!(
                out,
                "{what}: {stacks} data stacks + {regions} {extra} = {sum} regions"
            );
            sum
        };
        let main_roots = self.main_roots();
        let mainregions = describe(
            "main program",
            self.program_stacks(&main_roots),
            self.globalregions,
            "global stacks",
        );
        let workers = self.worker_entries();
        let mut workerregions: i64 = 0;
        for (name, sp) in &workers {
            let r = describe(
                &format!("worker `{name}`"),
                self.program_stacks(&[*sp]),
                self.thunkregions.get(sp).copied().unwrap_or(0),
                "argument and global stacks",
            );
            workerregions = workerregions.max(r);
        }
        if workers.is_empty() {
            let _ = writeln!(out, "thread cap: none, no workers");
        } else if workerregions == 0 {
            let _ = writeln!(out, "thread cap: none, no worker holds a region");
        } else {
            let spare = (total.min(i64::MAX as u64) as i64) - mainregions;
            let cap = if spare > workerregions {
                spare / workerregions
            } else {
                1
            };
            let _ = writeln!(
                out,
                "thread cap: {cap} workers (({total} - {mainregions}) / {workerregions}), what hardware_threads() reports at most"
            );
        }
        let mut fns: Vec<(String, FnSpecId)> = self
            .livespecs
            .iter()
            .copied()
            .filter(|&sp| self.stackneed.get(&Some(sp)).copied().unwrap_or(0) != 0)
            .map(|sp| {
                (
                    self.ast.functions[self.ast.fnspecs[sp].sf].qname.clone(),
                    sp,
                )
            })
            .collect();
        fns.sort_by(|a, b| {
            let na = self.stackneed.get(&Some(a.1)).copied().unwrap_or(0);
            let nb = self.stackneed.get(&Some(b.1)).copied().unwrap_or(0);
            nb.cmp(&na).then_with(|| a.0.cmp(&b.0))
        });
        for (name, sp) in fns {
            let own = self.stackown.get(&Some(sp)).copied().unwrap_or(0);
            let need = self.stackneed.get(&Some(sp)).copied().unwrap_or(0);
            let _ = writeln!(out, "fn {name}: {own} own, {need} with callees");
        }
        let init_need = self.stackneed.get(&None).copied().unwrap_or(0);
        if init_need != 0 {
            let init_own = self.stackown.get(&None).copied().unwrap_or(0);
            let _ = writeln!(
                out,
                "global initializers: {init_own} own, {init_need} with callees"
            );
        }
        out
    }

    pub fn is_void_t(&self, t: Option<TypeId>) -> bool {
        t.is_none_or(|tid| matches!(self.ast.types[tid].kind, TypeKind::Void))
    }

    pub fn int_size(s: IntStorage) -> i64 {
        (int_bits(s) / 8) as i64
    }

    pub fn tag_store(&self, en: EnumId) -> IntStorage {
        if self.ast.enums[en].variants.len() <= 256 {
            IntStorage::U8
        } else {
            IntStorage::U16
        }
    }

    pub fn tag_size(&self, en: EnumId) -> i64 {
        Self::int_size(self.tag_store(en))
    }

    pub fn v_tmp(&mut self) -> String {
        let n = self.vtmpn;
        self.vtmpn += 1;
        format!("v{n}")
    }

    pub fn note_stack_call(&mut self, callee: Option<FnSpecId>, ln: Line) {
        let offset = self.stknext;
        self.stackcalls
            .entry(self.curspec)
            .or_default()
            .push(StackCall {
                callee,
                offset,
                line: ln,
            });
    }

    pub fn fl_entry_size(d: &VarDef) -> &'static str {
        if d.reusable == RU_SLICES {
            "GS_SPAN_NODE"
        } else {
            "8"
        }
    }

    pub fn inc_open_at(&mut self, stk: &str) {
        *self.openat.entry(stk.to_string()).or_default() += 1;
    }

    pub fn dec_open_at(&mut self, stk: &str) {
        if let Some(v) = self.openat.get_mut(stk) {
            *v -= 1;
        }
    }

    pub fn with_open_at<R, F: FnOnce(&mut Self) -> R>(&mut self, stk: &str, f: F) -> R {
        self.inc_open_at(stk);
        let r = f(self);
        self.dec_open_at(stk);
        r
    }

    pub fn l(&mut self, s: impl AsRef<str>) {
        for line in s.as_ref().split('\n') {
            if !line.is_empty() {
                self.body.push_str(&" ".repeat(self.ind * 4));
            }
            self.body.push_str(line);
            self.body.push('\n');
        }
    }

    pub fn t(&mut self) -> String {
        let n = self.tmpn;
        self.tmpn += 1;
        format!("t{n}")
    }

    pub fn lbl(&mut self) -> String {
        let n = self.tmpn;
        self.tmpn += 1;
        format!("L{n}")
    }

    pub fn sp_idx(&self, k: i32) -> String {
        format!("GS({} + {k})", self.spexpr)
    }

    pub fn sp_top(&self) -> String {
        format!("{} + {}", self.spexpr, self.stknext)
    }

    pub fn no_stack_across_cycle_call(&self, callee: FnSpecId, ln: Line) {
        let Some(cur) = self.curspec else { return };
        if !self.ast.fnspecs[cur].in_cycle
            || !self.ast.fnspecs[callee].in_cycle
            || self.stknext == 0
        {
            return;
        }
        let cycle = |ast: &Ast, mut s: FnSpecId| -> FnSpecId {
            while let Some(link) = ast.fnspecs[s].cycle_link {
                s = link;
            }
            s
        };
        if cycle(self.ast, callee) != cycle(self.ast, cur) {
            return;
        }
        let cur_name = &self.ast.functions[self.ast.fnspecs[cur].sf].name;
        let cal_name = &self.ast.functions[self.ast.fnspecs[callee].sf].name;
        self.fail(
            ln,
            format!(
                "internal: {cur_name} holds {} data stack(s) across its call into the recursive cycle through {cal_name} (§7.8)",
                self.stknext
            ),
        );
    }

    pub fn large_fixed_on_stack(&self, t: TypeId) -> bool {
        self.is_large_fixed(t) && !self.curspec.is_some_and(|sp| self.ast.fnspecs[sp].in_cycle)
    }

    pub fn mark_flush(&mut self, reach: &str) {
        if self.markers {
            self.l(format!("{FLUSHMARK}{reach}"));
        }
    }

    pub fn mark_reload(&mut self, reach: &str) {
        if self.markers {
            self.l(format!("{RELOADMARK}{reach}"));
        }
    }

    pub fn with_cons_region<R, F: FnOnce(&mut Self) -> R>(&mut self, stk: &str, f: F) -> R {
        let id = self.mark_cons_begin(stk);
        let r = f(self);
        self.mark_loop_end(id);
        r
    }

    pub fn copy_fn() -> &'static str {
        "gs_memcpy"
    }

    pub fn elem_addr(&self, v: &ArrView, i: &str) -> String {
        if v.typedelems {
            format!("{} + {i}", v.elems)
        } else {
            let sz = self.fixed_size(v.elem.expect("ArrView elem missing"));
            format!("({}) + {i} * {sz}", v.elems)
        }
    }

    pub fn limited_cap(&self, lv: &Loc) -> String {
        if lv.val {
            self.arr_size(lv.t.expect("Loc t missing")).to_string()
        } else {
            format!("(int64_t)*(gs_u32 *)({})", lv.s)
        }
    }

    pub fn with_view_scope<R, F: FnOnce(&mut Self) -> R>(
        &mut self,
        refs: &[VarDefId],
        fields: &[FieldPath],
        f: F,
    ) -> R {
        let mut added = Vec::new();
        let mut addedfields = Vec::new();
        for &vd in refs {
            if self.add_view(vd) {
                added.push(vd);
            }
        }
        for fp in fields {
            if self.add_field_view(fp) {
                addedfields.push((self.field_root(fp.0), fp.1.clone()));
            }
        }
        let r = f(self);
        for vd in added {
            self.views.remove(&vd);
        }
        for k in addedfields {
            self.fieldviews.remove(&k);
        }
        r
    }

    pub fn with_fill_scope<R, F: FnOnce(&mut Self) -> R>(
        &mut self,
        n: NodeId,
        t: TypeId,
        f: F,
    ) -> R {
        let mut added = Vec::new();
        self.freeze_fill(n, t, &mut added);
        let r = f(self);
        for node in added {
            self.fillvalues.remove(&node);
        }
        r
    }

    pub fn gen_x(&mut self, n: NodeId) -> String {
        if !self.substs.is_empty()
            && let Some(s) = self.substs.get(&n)
        {
            return s.clone();
        }
        if let Some(lv) = self.fillvalues.get(&n).cloned() {
            let line = self.ast.nodes[n].line;
            let t = lv.t.expect("fillvalues Loc missing t");
            return self.load_loc(lv, t, line);
        }
        self.cg_x(n)
    }

    pub fn gen_any(&mut self, n: NodeId, d: Dst) {
        if self.fillvalues.contains_key(&n) {
            self.leaf_any(n, &d);
        } else {
            self.cg_any(n, d);
        }
    }

    pub fn gen_stmt2(&mut self, n: NodeId) {
        self.cg_stmt(n);
    }

    pub fn bump(&mut self, stk: &str, n: &str) {
        let tw = self.top_w(stk);
        self.l(format!("{tw} += {n};"));
    }

    pub fn needs_result_location(&self, t: TypeId) -> bool {
        self.is_fix(t)
            && !matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            && self.has_rel_ref(t)
    }

    pub fn lit_count(&self, al: NodeId) -> i64 {
        let NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            ..
        } = &self.ast.nodes[al].kind
        else {
            unreachable!("not an ArrayLit")
        };
        if fill_val.is_none() {
            return elems.len() as i64;
        }
        let fc = fill_count.expect("fill_count missing");
        let NodeKind::IntLit { val, .. } = self.ast.nodes[fc].kind else {
            unreachable!("fill_count not evaluated to IntLit")
        };
        val
    }

    pub fn with_name_scope<R, F: FnOnce(&mut Self) -> R>(&mut self, f: F) -> R {
        let vnames = self.vnames.clone();
        let vstk = self.vstk.clone();
        let vpool = self.vpool.clone();
        let r = f(self);
        self.vnames = vnames;
        self.vstk = vstk;
        self.vpool = vpool;
        r
    }

    pub fn prefix_bytes(ls: IntStorage) -> i64 {
        if ls == IntStorage::Varint {
            1
        } else {
            Self::int_size(ls)
        }
    }

    pub fn fn_attrs(sp: &FnSpec) -> &'static str {
        if sp.out_of_line {
            "GS_NOINLINE "
        } else if sp.c_inline {
            "GS_INLINE "
        } else {
            ""
        }
    }

    pub fn param_fields(&mut self, t: TypeId, pool: bool) -> Vec<(String, String)> {
        const POOL_FIELDS: [(&str, &str); 4] = [
            ("gs_rhdr *", "hdr"),
            ("gs_stack *", "stk"),
            ("gs_rhdr *", "fl"),
            ("gs_stack *", "flstk"),
        ];
        const SLICE_FIELDS: [(&str, &str); 2] = [("void *", "data"), ("int64_t ", "len")];
        let p: &[(&str, &str)] = match () {
            _ if pool => &POOL_FIELDS,
            _ if self.is_fat_ref(t) => &POOL_FIELDS[..2],
            _ if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) => &SLICE_FIELDS,
            _ => &[],
        };
        p.iter().map(|&(a, b)| (a.into(), b.into())).collect()
    }

    pub fn push_arg(&mut self, args: &mut Vec<String>, t: TypeId, pool: bool, v: &str) {
        let fs = self.param_fields(t, pool);
        if fs.is_empty() {
            return args.push(v.into());
        }
        let mut x = v.to_string();
        if !Self::is_cname(v) {
            let ty = if pool {
                "gs_pref".into()
            } else {
                self.ct(t, false)
            };
            x = self.t();
            self.l(format!("{ty} {x} = {v};"));
        }
        for (_, f) in fs {
            args.push(format!("{x}.{f}"));
        }
    }

    fn add_val(&mut self, p: &mut Vec<String>, t: TypeId, ct: &str, pn: &str, fl: (bool, bool)) {
        let (pool, d) = fl;
        let fs = self.param_fields(t, pool);
        if fs.is_empty() {
            return p.push(format!("{ct} {pn}"));
        }
        let mut sets = String::new();
        for (f_ty, f_name) in fs {
            let base = format!("{pn}_{f_name}");
            let m = if d { self.unique2(&base) } else { base };
            p.push(format!("{f_ty}{m}"));
            let _ = write!(sets, " {pn}.{f_name} = {m};");
        }
        d.then(|| writeln!(self.paramcopies, "    {ct} {pn};{sets}"));
    }

    fn emit_split_root(&mut self, p: &mut Vec<String>, pt: TypeId, pn: &str, d: bool) {
        let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind else {
            unreachable!()
        };
        let ri = self.si(sub);
        let mut sets = String::new();
        let (line, st) = (self.ast.types[pt].line, self.ast.structinsts[ri].st);
        for (f, &ft_opt) in self.ast.structinsts[ri].ftypes.clone().iter().enumerate() {
            let Some(ft) = ft_opt else { continue };
            let rt = self.ast.ref_to(ft, line, false);
            let fn_name = Self::sanitize(&self.ast.structs[st].fields[f].name);
            let mut fs = self.param_fields(rt, false);
            if fs.is_empty() {
                fs.push((format!("{} ", self.ct(rt, true)), String::new()));
            }
            for (c_ty, member) in fs {
                let (mut path, mut base) = (fn_name.clone(), format!("{pn}_{fn_name}"));
                if !member.is_empty() {
                    path = format!("{fn_name}.{member}");
                    base = format!("{pn}_{fn_name}_{member}");
                }
                let m = if d { self.unique2(&base) } else { base };
                p.push(format!("{c_ty}{m}"));
                let _ = write!(sets, " {pn}.{path} = {m};");
            }
        }
        if d {
            let ct = self.ct(sub, false);
            let _ = writeln!(self.paramcopies, "    {ct} {pn};{sets}");
        }
    }

    fn emit_p(&mut self, p: &mut Vec<String>, n: &str, v: VarDefId, t: TypeId, fl: u8) {
        let (d, is_fv, pool) = (fl & 1 != 0, fl & 2 != 0, fl & 4 != 0);
        if pool {
            self.emit_core_types();
            self.add_val(p, t, "gs_pref", n, (true, d));
        } else if !is_fv && self.splitroots.contains(&v) {
            self.emit_split_root(p, t, n, d);
        } else if self.is_resz(t) {
            self.emit_core_types();
            let (st, star) = (format!("{n}_stk"), if is_fv { "*" } else { "" });
            p.push(format!("{} {star}{n}", self.rz_ct(t)));
            p.push(format!("gs_stack *{st}"));
            if d {
                self.vstk.insert(v, st);
                is_fv.then(|| self.fvptr.insert(v));
            }
        } else if self.is_bytes_t(t) {
            p.push(format!("uint8_t *{n}"));
        } else if !is_fv && !self.is_large_fixed(t) {
            let ct = self.ct(t, true);
            self.add_val(p, t, &ct, n, (false, d));
        } else {
            let ty = if is_fv {
                self.var_ct(v)
            } else {
                self.ct(t, true)
            };
            p.push(format!("{ty} *{n}"));
            d.then(|| self.fvptr.insert(v));
        }
    }

    pub fn sig_params(&mut self, sp: FnSpecId, decls: bool, er: bool) -> String {
        decls.then(|| self.paramcopies.clear());
        let mut p = Vec::new();
        let params = self.ast.fnspecs[sp].params.clone();
        let arg_types = self.ast.fnspecs[sp].arg_types.clone();
        for (i, (&vd, &pt)) in params.iter().zip(&arg_types).enumerate() {
            let n = if decls {
                self.local_name(vd)
            } else {
                format!("p{i}")
            };
            let fl = decls as u8 | ((self.is_pool_param(sp, i) as u8) << 2);
            self.emit_p(&mut p, &n, vd, pt, fl);
        }
        for (i, &fv) in self.sinfo[&sp].freevars.clone().iter().enumerate() {
            let (reusable, fv_ty) = (
                self.ast.vardefs[fv].reusable,
                self.ast.vardefs[fv].ty.expect("fv type"),
            );
            let n = if decls {
                self.local_name(fv)
            } else {
                format!("fv{i}")
            };
            let fl = decls as u8 | 2 | (((reusable != 0) as u8) << 2);
            self.emit_p(&mut p, &n, fv, fv_ty, fl);
        }
        let cret = self.sinfo[&sp].cret;
        for (i, &rt) in self.ast.fnspecs[sp].rets.clone().iter().enumerate() {
            let resz_or_er = self.is_resz(rt) || (er && i == 0);
            (resz_or_er || self.is_bytes_t(rt)).then(|| p.push(format!("gs_stack *gs_dst{i}")));
            if resz_or_er {
                let rl = if self.is_resz(rt) && self.is_frame_obj(rt) {
                    self.ct(rt, true)
                } else {
                    "gs_i64".into()
                };
                p.push(format!("{rl} *gs_rl{i}"));
            } else if !self.is_bytes_t(rt) && (i as i32) != cret {
                p.push(format!("{} *gs_r{i}", self.ct(rt, true)));
            }
        }
        let si = &self.sinfo[&sp];
        si.needssp.then(|| p.push("int64_t gs_sp".into()));
        si.located.then(|| p.push("const gs_loc *gs_at".into()));
        if p.is_empty() {
            "void".into()
        } else {
            p.join(", ")
        }
    }

    pub fn sig_ret(&mut self, sp: FnSpecId) -> String {
        let c = self.sinfo[&sp].cret;
        if c >= 0 {
            let rt = self.ast.fnspecs[sp].rets[c as usize];
            self.ct(rt, false)
        } else {
            "void".into()
        }
    }
}
