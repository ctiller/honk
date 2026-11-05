pub mod builtins_arr_pool;
pub mod builtins_core;
pub mod builtins_threads_bytes;
pub mod calls;
pub mod construct_adt_fo;
pub mod construct_lits;
pub mod construct_stores;
pub mod emit_globals_main;
pub mod emit_spec;
pub mod frames_specs;
pub mod frames_tops_scopes;
pub mod nodes_expr;
pub mod nodes_stmt;
pub mod render;
pub mod stacks;
pub mod state;
pub mod stmts_assign_ret;
pub mod stmts_loops;
pub mod types_ct_size;
pub mod types_layout;
pub mod types_verify_eq;
pub mod values_branch_spec;
pub mod values_index_place;
pub mod values_loc;
pub mod values_ops_simd;

pub use state::*;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use crate::ast::*;
use crate::diag::{CompileError, Diagnostic, Line};
use crate::frontmatter::split_frontmatter;
use crate::token::{ArrayKind, IntStorage};

impl<'a> CodeGen<'a> {
    pub fn new(
        ast: &'a mut Ast,
        library: bool,
        norfcheck: bool,
        maxstacks: i64,
    ) -> Self {
        let file_line_offsets = ast
            .sources
            .iter()
            .map(|(_, src)| {
                split_frontmatter(src)
                    .ok()
                    .filter(|fm| fm.present)
                    .map_or(0, |fm| fm.body_line.saturating_sub(1))
            })
            .collect();
        Self {
            ast,
            file_line_offsets,
            predefs: String::new(),
            tdecls: String::new(),
            pdata: String::new(),
            data: String::new(),
            gblock: String::new(),
            threadglobals: HashMap::new(),
            protos: String::new(),
            usedexterns: Vec::new(),
            dlbinds: 0,
            code: String::new(),
            exportprotos: String::new(),
            usesthreads: false,
            library,
            norfcheck,
            filerefs: BTreeMap::new(),
            locrefs: BTreeMap::new(),
            layouts: HashMap::new(),
            used: HashSet::new(),
            ixmangles: HashMap::new(),
            mangleowners: HashMap::new(),
            mangles: HashSet::new(),
            ctypes: HashMap::new(),
            corebuiltins: false,
            cdefined: HashSet::new(),
            slicects: HashSet::new(),
            tagenums: HashSet::new(),
            tagprefix: HashMap::new(),
            tagbases: HashSet::new(),
            varianttypes: HashMap::new(),
            sizefns: HashSet::new(),
            eqfns: HashSet::new(),
            verifyfns: HashSet::new(),
            vtmpn: 0,
            sinfo: HashMap::new(),
            livespecs: Vec::new(),
            stackcalls: HashMap::new(),
            stackown: HashMap::new(),
            stackneed: HashMap::new(),
            globalregions: 0,
            thunkregions: HashMap::new(),
            maxstacks,
            fromids: HashMap::new(),
            fromemitted: HashSet::new(),
            paramcopies: String::new(),
            curspec: None,
            emiter: false,
            ernames: HashMap::new(),
            erqueue: Vec::new(),
            body: String::new(),
            ind: 1,
            tmpn: 0,
            stknext: 0,
            stkmax: 0,
            spexpr: String::new(),
            fnused: HashSet::new(),
            fnnextsuffix: HashMap::new(),
            vnames: HashMap::new(),
            vstk: HashMap::new(),
            vpool: HashMap::new(),
            fvptr: BTreeSet::new(),
            nrvo: HashMap::new(),
            fdstsaves: Vec::new(),
            openat: HashMap::new(),
            dsttop0: Vec::new(),
            cscopes: Vec::new(),
            toporder: Vec::new(),
            growth: Vec::new(),
            loopparent: Vec::new(),
            loopstack: Vec::new(),
            lenslots: Vec::new(),
            cachetops: false,
            topown: false,
            topglob: false,
            topcap: false,
            topdst: false,
            reftops: false,
            refstkexprs: BTreeSet::new(),
            capstkexprs: BTreeSet::new(),
            gstkexprs: BTreeSet::new(),
            markers: false,
            loopcons: Vec::new(),
            gnames: HashMap::new(),
            gstks: HashMap::new(),
            gpools: HashMap::new(),
            poolbases: Vec::new(),
            poolglobals: BTreeSet::new(),
            refalias: HashMap::new(),
            aliaspath: HashMap::new(),
            aliasbound: BTreeSet::new(),
            capturedvars: BTreeSet::new(),
            knownrootparams: HashMap::new(),
            splitroots: BTreeSet::new(),
            views: HashMap::new(),
            fieldviews: BTreeMap::new(),
            fillvalues: HashMap::new(),
            locnow: false,
            strdata: HashMap::new(),
            strval: HashMap::new(),
            blobdata: BTreeMap::new(),
            relrootmax: 0,
            termjump: false,
            divmagic: HashMap::new(),
            refdlocals: BTreeSet::new(),
            refdspec: None,
            substs: HashMap::new(),
            queues: HashMap::new(),
            growu8: None,
            renderfns: HashMap::new(),
            renderqueue: Vec::new(),
            rendering: Vec::new(),
            thunks: HashMap::new(),
            gstatic: BTreeMap::new(),
            gshared: BTreeSet::new(),
            head: String::new(),
            result: String::new(),
        }
    }

    pub fn generate(
        ast: &'a mut Ast,
        runtime_ext_text: &str,
        headers: &[String],
        norfcheck: bool,
        library: bool,
        maxstacks: i64,
    ) -> Self {
        let mut cg = Self::new(ast, library, norfcheck, maxstacks);
        cg.run(runtime_ext_text, headers);
        cg
    }

    pub fn run(&mut self, runtime_ext_text: &str, headers: &[String]) {
        for t in &self.ast.types {
            if let TypeKind::Ref {
                pool: Some(p), ..
            } = t.kind
            {
                self.poolglobals.insert(p);
            }
        }
        self.compute_rel_root_max();
        self.collect_specs();
        let live = self.livespecs.clone();
        for sp in &live {
            if let Some(info) = self.sinfo.get(sp) {
                for &fv in &info.freevars {
                    self.capturedvars.insert(fv);
                }
            }
        }
        self.find_known_root_params();
        self.find_split_root_params();
        if !self.fromids.is_empty() {
            self.data.push_str("static GS_TLS int32_t gs_rf;\n");
        }
        self.emit_global_decls();
        for &sp in &live {
            let ret = self.sig_ret(sp);
            let params = self.sig_params(sp, false, false);
            let attrs = Self::fn_attrs(&self.ast.fnspecs[sp]);
            let cname = self.sinfo[&sp].cname.clone();
            let _ = writeln!(self.protos, "static {attrs}{ret} {cname}({params});");
        }
        for &sp in &live {
            self.emit_spec(sp, false);
        }
        self.emit_global_init();
        let mut i = 0;
        while i < self.erqueue.len() {
            let sp = self.erqueue[i];
            self.emit_spec(sp, true);
            i += 1;
        }
        let mut r_idx = 0;
        while r_idx < self.renderqueue.len() {
            let req = self.renderqueue[r_idx].clone();
            self.emit_render_fn(req);
            r_idx += 1;
        }
        self.emit_program_init();
        self.emit_exports();
        if !self.library {
            self.emit_main();
        }
        if self.usesthreads {
            self.predefs = "#define GS_NEED_THREADS 1\n".to_string();
        }
        let gblock_body = if self.gblock.is_empty() {
            "    uint8_t gs_none;\n"
        } else {
            &self.gblock
        };
        let gl_def = if self.usesthreads {
            "#define GS_GL ((gs_globals_t *)gs_gl)\n"
        } else {
            "#define GS_GL (&gs_globals_main)\n"
        };
        let _ = write!(
            self.data,
            "typedef struct {{\n{gblock_body}}} gs_globals_t;\nstatic gs_globals_t gs_globals_main;\n{gl_def}"
        );
        let num_specs = self.ast.fnspecs.len();
        for sp in 0..num_specs {
            let sf = self.ast.fnspecs[sp].sf;
            if !self.ast.functions[sf].is_extern {
                continue;
            }
            let arg_types = self.ast.fnspecs[sp].arg_types.clone();
            let rets = self.ast.fnspecs[sp].rets.clone();
            for t in arg_types {
                self.ct(t, true);
                if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind
                    && !self.is_resz(sub)
                {
                    self.ct(sub, true);
                }
            }
            for t in rets {
                self.ct(t, true);
            }
        }
        let mut externs = String::new();
        if !self.usedexterns.is_empty() || !runtime_ext_text.is_empty() {
            self.emit_core_types();
            let u8_ty = self.ast.int_types[IntStorage::U8 as usize];
            let sl_u8 = self.ast.slice_of(u8_ty, Line::default());
            self.ct(sl_u8, true);
        }
        let used_ext = self.usedexterns.clone();
        for sp in &used_ext {
            let sf = self.ast.fnspecs[*sp].sf;
            let dylib_empty = self.ast.functions[sf].dylib.is_empty();
            let cname = self.ast.functions[sf].cname.clone();
            if dylib_empty && runtime_ext_text.contains(&format!(" {cname}(")) {
                continue;
            }
            externs.push_str(&self.extern_proto(*sp));
        }
        let dllibs = self.dl_libs();
        if !dllibs.is_empty() {
            let spelling = |s: &str| {
                if s.is_empty() {
                    "0".to_string()
                } else {
                    Self::c_str(s.as_bytes())
                }
            };
            externs.push_str("static const gs_dllib gs_dllibs[] = {\n");
            for lib in &dllibs {
                let _ = writeln!(
                    externs,
                    "    {{ {}, {}, {}, {} }},",
                    Self::c_str(lib.name.as_bytes()),
                    spelling(&lib.on_windows),
                    spelling(&lib.on_macos),
                    spelling(&lib.on_linux)
                );
            }
            externs.push_str("};\nstatic const gs_dlbind gs_dlbinds[] = {\n");
            let mut n = 0;
            for &sp in &used_ext {
                let sf = self.ast.fnspecs[sp].sf;
                if self.ast.functions[sf].dylib.is_empty() {
                    continue;
                }
                n += 1;
                assert!(n <= self.dlbinds);
                let d = self.dl_spelling(sp);
                let lib_idx = dllibs
                    .iter()
                    .position(|l| Self::same_dylib(l, &d))
                    .unwrap_or(0);
                let cname = Self::c_str(self.ast.functions[sf].cname.as_bytes());
                let slot = self.dl_slot(sp);
                let _ = writeln!(externs, "    {{ {lib_idx}, {cname}, (void **)&{slot} }},");
            }
            externs.push_str("};\n");
        }
        let mut includes = String::new();
        for inc in headers {
            let inc_slash = inc.replace('\\', "/");
            let _ = writeln!(includes, "#include \"{inc_slash}\"");
        }
        let _ = write!(
            self.head,
            "\n/* ---- types ---- */\n#pragma pack(push, 1)\n{}{}\
             #pragma pack(pop)\n\n/* ---- data ---- */\n{}",
            self.tdecls, self.pdata, self.data
        );
        let _ = write!(
            self.result,
            "\n/* ---- includes ---- */\n{includes}\
             \n/* ---- extern prototypes ---- */\n{externs}\
             \n/* ---- prototypes ---- */\n{}\
             \n/* ---- code ---- */\n{}",
            self.protos, self.code
        );
    }

    pub fn fail(&self, l: Line, msg: impl AsRef<str>) -> ! {
        let mut s = format!("codegen: {}", msg.as_ref());
        if l.file_idx < self.ast.sources.len() {
            s = format!("{}:{}: {s}", self.ast.sources[l.file_idx].0, l.line);
        }
        let mut d = Diagnostic::new(l.file_idx, l.line, l.col, s.clone());
        d.text = s.clone();
        std::panic::panic_any(CompileError::with_diags(s, vec![d]));
    }

    pub fn c_str(v: &[u8]) -> String {
        let mut s = String::from("\"");
        let split = v.len() > 4000;
        let mut piece = 0usize;
        for (i, &u) in v.iter().enumerate() {
            let c = u as char;
            if u == b'"' || u == b'\\' {
                s.push('\\');
                s.push(c);
            } else if (32..127).contains(&u) {
                s.push(c);
            } else {
                let _ = write!(s, "\\{u:03o}");
            }
            if split && (u == b'\n' || { piece += 1; piece == 4000 }) && i + 1 < v.len() {
                s.push_str("\"\n    \"");
                piece = 0;
            }
        }
        s.push('"');
        s
    }

    pub fn runtime_line(&self, l: Line) -> usize {
        let off = self
            .file_line_offsets
            .get(l.file_idx)
            .copied()
            .unwrap_or(0);
        l.line.saturating_sub(off)
    }

    pub fn cur_info(&self) -> Option<&SpecInfo> {
        self.curspec.and_then(|sp| self.sinfo.get(&sp))
    }

    pub fn file_ref(&mut self, l: Line) -> String {
        if let Some(name) = self.filerefs.get(&l.file_idx) {
            return name.clone();
        }
        let mut f = if l.file_idx < self.ast.sources.len() {
            self.ast.sources[l.file_idx].0.clone()
        } else {
            "?".to_string()
        };
        f = f.replace('\\', "/");
        let idx = self.filerefs.len();
        let name = self.unique(format!("gs_file{idx}"));
        let _ = writeln!(
            self.data,
            "static const char {name}[] = {};",
            Self::c_str(f.as_bytes())
        );
        self.filerefs.insert(l.file_idx, name.clone());
        name
    }

    pub fn at_caller(&self, l: Line) -> bool {
        self.cur_info().is_some_and(|info| info.located) && self.ast.stdlib_file(l.file_idx)
    }

    pub fn loc_file(&mut self, l: Line) -> String {
        if self.at_caller(l) {
            "gs_at->file".to_string()
        } else {
            self.file_ref(l)
        }
    }

    pub fn loc_line(&self, l: Line) -> String {
        if self.at_caller(l) {
            "gs_at->line".to_string()
        } else {
            self.runtime_line(l).to_string()
        }
    }

    pub fn loc_args(&mut self, l: Line) -> String {
        let f = self.loc_file(l);
        let ln = self.loc_line(l);
        format!("{f}, {ln}")
    }

    pub fn caller_loc(&mut self, l: Line) -> String {
        if self.at_caller(l) {
            return "gs_at".to_string();
        }
        let rline = self.runtime_line(l);
        let key = (l.file_idx, rline);
        if let Some(name) = self.locrefs.get(&key) {
            return format!("&{name}");
        }
        let file = self.file_ref(l);
        let idx = self.locrefs.len();
        let name = self.unique(format!("gs_loc{idx}"));
        let _ = writeln!(
            self.data,
            "static const gs_loc {name} = {{ {file}, {rline} }};"
        );
        self.locrefs.insert(key, name.clone());
        format!("&{name}")
    }

    pub fn ovf_loc_args(&mut self, s: IntStorage, l: Line) -> String {
        if is_unsigned(s) {
            String::new()
        } else {
            format!(", {}", self.loc_args(l))
        }
    }

    pub fn dl_slot(&self, sp: FnSpecId) -> String {
        let pos = self
            .usedexterns
            .iter()
            .position(|&x| x == sp)
            .expect("used extern not found");
        let sf = self.ast.fnspecs[sp].sf;
        assert!(!self.ast.functions[sf].dylib.is_empty());
        format!("gs_dl{pos}_{}", self.ast.functions[sf].cname)
    }

    pub fn dl_call(&self, sp: FnSpecId) -> String {
        format!("{}_call", self.dl_slot(sp))
    }

    pub fn dl_spelling(&self, sp: FnSpecId) -> DylibSpelling {
        let sf = self.ast.fnspecs[sp].sf;
        let mut r = DylibSpelling {
            name: self.ast.functions[sf].dylib.clone(),
            ..Default::default()
        };
        let pkg = self.ast.file_pkg[self.ast.functions[sf].line.file_idx];
        for p in [pkg, 0] {
            for d in &self.ast.packages[p].dylibs {
                if d.name != r.name {
                    continue;
                }
                for plat in ["_windows", "_macos", "_linux"] {
                    let s = if d.on(plat).is_empty() {
                        &d.any
                    } else {
                        d.on(plat)
                    };
                    if !s.is_empty() {
                        match plat {
                            "_windows" => r.on_windows = s.to_string(),
                            "_macos" => r.on_macos = s.to_string(),
                            _ => r.on_linux = s.to_string(),
                        }
                    }
                }
            }
        }
        r
    }

    pub fn same_dylib(a: &DylibSpelling, b: &DylibSpelling) -> bool {
        a.name == b.name
            && a.on_windows == b.on_windows
            && a.on_macos == b.on_macos
            && a.on_linux == b.on_linux
    }

    pub fn dl_libs(&self) -> Vec<DylibSpelling> {
        let mut firsts: Vec<(Line, DylibSpelling)> = Vec::new();
        for &sp in &self.usedexterns {
            let sf = self.ast.fnspecs[sp].sf;
            if self.ast.functions[sf].dylib.is_empty() {
                continue;
            }
            let l = self.ast.functions[sf].line;
            let d = self.dl_spelling(sp);
            if let Some(existing) = firsts.iter_mut().find(|f| Self::same_dylib(&f.1, &d)) {
                if (l.file_idx, l.line) < (existing.0.file_idx, existing.0.line) {
                    existing.0 = l;
                }
            } else {
                firsts.push((l, d));
            }
        }
        firsts.sort_by_key(|a| (a.0.file_idx, a.0.line));
        firsts.into_iter().map(|(_, d)| d).collect()
    }

    pub fn arr_size(&self, t: TypeId) -> i64 {
        match &self.ast.types[t].kind {
            TypeKind::Array {
                size, size_expr, ..
            } => {
                assert!(*size >= 0 || size_expr.is_none());
                *size
            }
            _ => unreachable!("not an array type"),
        }
    }

    pub fn any_field<F: FnMut(&Self, TypeId) -> bool>(&self, t: TypeId, mut f: F) -> bool {
        for run in self.field_runs(t) {
            for ft in run.ftypes.into_iter().flatten() {
                if f(self, ft) {
                    return true;
                }
            }
        }
        false
    }

    pub fn each_field<F: FnMut(&Self, TypeId)>(&self, t: TypeId, mut f: F) {
        for run in self.field_runs(t) {
            for ft in run.ftypes.into_iter().flatten() {
                f(self, ft);
            }
        }
    }

    pub fn is_fix(&self, t: TypeId) -> bool {
        self.cls(t) == SizeClass::Fixed
    }

    pub fn is_resz(&self, t: TypeId) -> bool {
        self.cls(t) == SizeClass::Resizable
    }

    pub fn is_root(&self, t: TypeId) -> bool {
        self.cls(t) == SizeClass::Root
    }

    pub fn is_bytes_t(&self, t: TypeId) -> bool {
        matches!(self.cls(t), SizeClass::Variable | SizeClass::Resizable)
    }

    pub fn is_large_fixed(&self, t: TypeId) -> bool {
        self.is_fix(t) && self.fixed_size(t) > NATIVE_VALUE_LIMIT
    }

    pub fn needs_stack(&self, t: TypeId) -> bool {
        self.is_bytes_t(t)
            || self.is_large_fixed(t)
            || (self.is_root(t) && self.any_field(t, |cg, ft| cg.needs_stack(ft)))
    }

    pub fn is_static_limited(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Array {
                akind: ArrayKind::Limited,
                ..
            }
        ) && self.is_fix(t)
    }

    pub fn is_frame_obj(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Struct { .. })
            && self.ast.structinsts[self.si(t)].frame_obj
    }

    pub fn rz_ct(&mut self, t: TypeId) -> String {
        if self.is_frame_obj(t) {
            self.ct(t, true)
        } else {
            "gs_rhdr".to_string()
        }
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
        for _ in 0..(self.ind * 4) {
            self.body.push(' ');
        }
        self.body.push_str(s.as_ref());
        self.body.push('\n');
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
        self.is_large_fixed(t)
            && !self
                .curspec
                .is_some_and(|sp| self.ast.fnspecs[sp].in_cycle)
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
        self.is_fix(t) && !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) && self.has_rel_ref(t)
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
}
