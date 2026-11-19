pub mod branch_context;
pub mod builtins_callee_live_shrinks;
pub mod builtins_callee_shrinks;
pub mod builtins_eval;
pub mod builtins_eval_ops;
pub mod builtins_grows;
pub mod builtins_grows_record;
pub mod builtins_holders;
pub mod builtins_holders_check;
pub mod builtins_kill;
pub mod builtins_kill_record;
pub mod builtins_render;
pub mod builtins_stores;
pub mod builtins_stores_callee;
pub mod builtins_views;
pub mod builtins_views_live;
pub mod calls_body;
pub mod calls_body_record;
pub mod calls_cycle;
pub mod calls_cycle_thread;
pub mod calls_dispatch;
pub mod calls_extern;
pub mod calls_match;
pub mod calls_match_unify;
pub mod calls_resolve;
pub mod calls_resolve_overload;
pub mod calls_return;
pub mod calls_return_merge;
pub mod calls_spec;
pub mod calls_spec_env;
mod component_pools;
mod constant_scopes;
pub mod diag_subst;
pub mod expansion;
pub mod expansion_consts;
pub mod exprs_casts;
pub mod exprs_const;
pub mod exprs_fit;
pub mod exprs_fit_bounds;
pub mod exprs_init_lit;
pub mod exprs_init_stmt;
pub mod exprs_lval;
pub mod exprs_lval_operands;
pub mod exprs_num;
pub mod exprs_num_binary;
pub mod exprs_value;
pub mod exprs_value_ref;
pub mod flow_assign;
mod flow_assign_render;
pub mod flow_branch;
pub mod flow_compound;
pub mod flow_decl;
pub mod flow_defer;
pub mod flow_grow_shrink;
pub mod flow_loop_jumps;
pub mod flow_loops;
pub mod flow_match;
pub mod flow_project;
pub mod flow_prov;
pub mod flow_scope;
mod handler_captures;
pub mod inline_helpers;
pub mod inline_roots;
mod kill_params;
mod local_constants;
mod mentions;
mod names;
pub mod nodes_lit;
pub mod nodes_ops;
pub mod nodes_struct_lit;
mod pool_regions;
mod resource_borrows;
mod resource_liveness;
mod resource_places;
mod resource_slots;
mod resources;
pub mod rights;
mod rights_capture;
mod rights_local;
mod rights_shrink;
mod rights_source;
pub mod roots_unreached;
pub mod self_offset;
pub mod shrink_msg;
pub mod state;
pub mod subst_types;
pub mod types_inst;
pub mod types_named_result;
pub mod types_pool_members;
pub mod types_pools;
pub mod types_props;
pub mod types_readback;
pub mod types_validate;

pub use state::*;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Once;

use crate::ast::*;
use crate::diag::{CompileError, Diagnostic, Line};
use crate::token::IntStorage;
use crate::type_queries::StableTypeGraph;

static PANIC_HOOK_INIT: Once = Once::new();

pub fn ensure_tc_panic_hook() {
    PANIC_HOOK_INIT.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<TcAbort>() {
                return;
            }
            prev(info);
        }));
    });
}

#[derive(Clone)]
pub struct GlobalFlow {
    pub v: VarDefId,
    pub assigned: bool,
    pub maybe_assigned: bool,
    pub narrowed: Option<TypeId>,
}

#[derive(Clone)]
pub struct Checkpoint {
    pub frames: usize,
    pub scopes: usize,
    pub vars: usize,
    pub localfns: usize,
    pub blockpos: usize,
    pub outerbodies: usize,
    pub cyclerounds: usize,
    pub typechain: usize,
    pub laterpointees: usize,
    pub fnspecs: usize,
    pub structinsts: usize,
    pub enuminsts: usize,
    pub typesbuilding: i32,
    pub deferbodies: i32,
    pub cur: BodyState,
    pub globals: Vec<GlobalFlow>,
    pub curdst: Dest,
    pub constslot: bool,
    pub inreturn: bool,
    pub retframe: Option<usize>,
    pub quiet: bool,
    pub unifytrial: bool,
    pub litrecord: bool,
    pub recordingrelative: bool,
    pub callforwarding: bool,
    pub pathslive: bool,
    pub rebuilding: bool,
    pub rootinit: Option<NodeId>,
    pub rootowner: Option<VarDefId>,
    pub retvalnode: Option<NodeId>,
    pub argpath: Option<NodeId>,
    pub joinpath: Option<NodeId>,
    pub extrabindings: Option<Vec<(String, TypeId)>>,
    pub bindonly: bool,
    pub ownexclude: Option<Vec<GenericParam>>,
    pub shrunkclass: Option<VarDefId>,
    pub shrunkclasstype: Option<TypeId>,
    pub callorder: CallOrder,
    pub replay: Replay,
    pub multidestnode: Option<NodeId>,
    pub multidests: Vec<Dest>,
    pub callresultdsts: Vec<Dest>,
    pub callresulttype: Option<TypeId>,
}

impl<'a> TypeCheck<'a> {
    pub fn checkpoint(&self) -> Checkpoint {
        let mut globals = Vec::new();
        for &g in &self.ast.globals {
            for &v in &self.ast.nodes[g].defs {
                globals.push(GlobalFlow {
                    v,
                    assigned: self.ast.vardefs[v].assigned,
                    maybe_assigned: self.ast.vardefs[v].maybe_assigned,
                    narrowed: self.ast.vardefs[v].narrowed,
                });
            }
        }
        Checkpoint {
            frames: self.frames.len(),
            scopes: self.scopes.len(),
            vars: self.vars.len(),
            localfns: self.localfns.len(),
            blockpos: self.blockpos.len(),
            outerbodies: self.outerbodies.len(),
            cyclerounds: self.cyclerounds.len(),
            typechain: self.typechain.len(),
            laterpointees: self.laterpointees.len(),
            fnspecs: self.ast.fnspecs.len(),
            structinsts: self.ast.structinsts.len(),
            enuminsts: self.ast.enuminsts.len(),
            typesbuilding: self.typesbuilding,
            deferbodies: self.deferbodies,
            cur: self.cur.clone(),
            globals,
            curdst: self.curdst.clone(),
            constslot: self.constslot,
            inreturn: self.inreturn,
            retframe: self.retframe,
            quiet: self.quiet,
            unifytrial: self.unifytrial,
            litrecord: self.litrecord,
            recordingrelative: self.recordingrelative,
            callforwarding: self.callforwarding,
            pathslive: self.pathslive,
            rebuilding: self.rebuilding,
            rootinit: self.rootinit,
            rootowner: self.rootowner,
            retvalnode: self.retvalnode,
            argpath: self.argpath,
            joinpath: self.joinpath,
            extrabindings: self.extrabindings.clone(),
            bindonly: self.bindonly,
            ownexclude: self.ownexclude.clone(),
            shrunkclass: self.shrunkclass,
            shrunkclasstype: self.shrunkclasstype,
            callorder: self.callorder.clone(),
            replay: self.replay.clone(),
            multidestnode: self.multidestnode,
            multidests: self.multidests.clone(),
            callresultdsts: self.callresultdsts.clone(),
            callresulttype: self.callresulttype,
        }
    }

    pub fn restore_checkpoint(&mut self, cp: Checkpoint) {
        self.frames.truncate(cp.frames);
        self.scopes.truncate(cp.scopes);
        self.vars.truncate(cp.vars);
        self.truncate_localfns(cp.localfns);
        self.blockpos.truncate(cp.blockpos);
        self.outerbodies.truncate(cp.outerbodies);
        self.cyclerounds.truncate(cp.cyclerounds);
        self.typechain.truncate(cp.typechain);
        self.laterpointees.truncate(cp.laterpointees);
        self.typesbuilding = cp.typesbuilding;
        self.deferbodies = cp.deferbodies;
        self.cur = cp.cur;
        self.reachable = true;
        self.fitnode = None;
        self.lastcallrets.clear();
        self.discovered.clear();
        self.redo = None;
        self.curdst = cp.curdst;
        self.constslot = cp.constslot;
        self.inreturn = cp.inreturn;
        self.retframe = cp.retframe;
        self.quiet = cp.quiet;
        self.unifytrial = cp.unifytrial;
        self.litrecord = cp.litrecord;
        self.recordingrelative = cp.recordingrelative;
        self.callforwarding = cp.callforwarding;
        self.pathslive = cp.pathslive;
        self.rebuilding = cp.rebuilding;
        self.rootinit = cp.rootinit;
        self.rootowner = cp.rootowner;
        self.retvalnode = cp.retvalnode;
        self.argpath = cp.argpath;
        self.joinpath = cp.joinpath;
        self.extrabindings = cp.extrabindings;
        self.bindonly = cp.bindonly;
        self.ownexclude = cp.ownexclude;
        self.shrunkclass = cp.shrunkclass;
        self.shrunkclasstype = cp.shrunkclasstype;
        self.callorder = cp.callorder;
        self.replay = cp.replay;
        self.multidestnode = cp.multidestnode;
        self.multidests = cp.multidests;
        self.callresultdsts = cp.callresultdsts;
        self.callresulttype = cp.callresulttype;

        for i in cp.fnspecs..self.ast.fnspecs.len() {
            if !self.ast.fnspecs[i].in_progress {
                continue;
            }
            self.ast.fnspecs[i].failed = true;
            self.ast.fnspecs[i].in_progress = false;
            self.ast.fnspecs[i].stale = false;
        }
        for i in cp.structinsts..self.ast.structinsts.len() {
            if !self.ast.structinsts[i].validated {
                self.ast.structinsts[i].failed = true;
            }
        }
        for i in cp.enuminsts..self.ast.enuminsts.len() {
            if !self.ast.enuminsts[i].validated {
                self.ast.enuminsts[i].failed = true;
            }
        }
        for g in cp.globals {
            self.ast.vardefs[g.v].assigned = g.assigned;
            self.ast.vardefs[g.v].maybe_assigned = g.maybe_assigned;
            self.ast.vardefs[g.v].narrowed = g.narrowed;
        }
    }

    pub fn check_root<F: FnOnce(&mut Self)>(&mut self, f: F, report: bool) -> bool {
        let cp = self.checkpoint();
        let res = catch_unwind(AssertUnwindSafe(|| f(self)));
        match res {
            Ok(()) => true,
            Err(payload) => match payload.downcast::<TcAbort>() {
                Ok(abort) => {
                    if let TcAbort::CompileError(e) = *abort
                        && report
                    {
                        self.report_error(&e);
                    }
                    self.restore_checkpoint(cp);
                    false
                }
                Err(other) => resume_unwind(other),
            },
        }
    }

    pub fn check_item<F: FnOnce(&mut Self)>(&mut self, f: F) {
        let res = catch_unwind(AssertUnwindSafe(|| f(self)));
        if let Err(payload) = res {
            match payload.downcast::<TcAbort>() {
                Ok(abort) => {
                    if let TcAbort::CompileError(e) = *abort
                        && self.itemerrors.insert(e.message.clone())
                    {
                        self.report_error(&e);
                    }
                }
                Err(other) => resume_unwind(other),
            }
        }
    }

    /// `e` is always made from a diagnostic (`CompileError::from_diag`).
    pub fn report_error(&mut self, e: &CompileError) {
        for d in &e.diags {
            self.ast.report(d.clone());
        }
    }

    pub fn new(ast: &'a mut Ast, library: bool, nomain: bool) -> Self {
        ensure_tc_panic_hook();
        let nodes_cap = ast.nodes.len();
        let temproot = ast.new_var_def("<temporary>".to_string(), Line::default());
        ast.vardefs[temproot].is_temp = true;
        ast.vardefs[temproot].depth = i32::MAX;
        let fntype = ast.new_type(
            TypeKind::Fn {
                has_sig: false,
                args: Vec::new(),
                rets: Vec::new(),
            },
            Line::default(),
        );
        let u8_ty = ast.int_types[IntStorage::U8 as usize];
        let u8slice = ast.slice_of(u8_ty, Line::default());
        let cu8slice = ast.slice_of(u8_ty, Line::default());
        ast.types[cu8slice].cq = true;
        let void_ty = ast.void_type;
        let nulltype = ast.ref_to(void_ty, Line::default(), true);

        let mut tc = Self {
            ast,
            stabletypes: StableTypeGraph::new(),
            arrayelements: HashMap::new(),
            cancontain: HashMap::new(),
            reachesthrough: HashMap::new(),
            library,
            nomain,
            frames: vec![Frame::new()],
            scopes: Vec::new(),
            blockpos: Vec::new(),
            expansionsize: 0,
            nodevals: HashMap::with_capacity(nodes_cap),
            vars: Vec::new(),
            localfns: Vec::new(),
            localfns_version: Default::default(),
            mention_memo: Default::default(),
            inst_site: None,
            rebuild_rhs: None,
            plain_ref_memo: Default::default(),
            localfnsets: BTreeSet::new(),
            scopeserial: 0,
            declsites: Vec::new(),
            declsite_fn_names: Default::default(),
            declsiteof: HashMap::new(),
            reachable: true,
            narrowedglobals: Vec::new(),
            inreturn: false,
            retframe: None,
            curdst: Dest::default(),
            callresultdsts: Vec::new(),
            callforwarding: false,
            callresulttype: None,
            defaulted_calls: Default::default(),
            multidestnode: None,
            multidests: Vec::new(),
            recordingrelative: false,
            rootinit: None,
            rootowner: None,
            constslot: false,
            temproot,
            fntype,
            u8slice,
            cu8slice,
            nulltype,
            quiet: false,
            warned: HashSet::new(),
            extrabindings: None,
            bindonly: false,
            ownexclude: None,
            pendingpools: HashMap::new(),
            typesbuilding: 0,
            typechain: Vec::new(),
            laterpointees: Vec::new(),
            pathslive: false,
            shrunkclass: None,
            shrunkclasstype: None,
            rebuilding: false,
            shrink_by_path: false,
            holder_flow: HolderFlow::default(),
            cyclerounds: Vec::new(),
            retvalnode: None,
            namedresultuses: Vec::new(),
            namedcomponents: HashMap::new(),
            poolglobals: BTreeSet::new(),
            poolowners: BTreeSet::new(),
            argpath: None,
            joinpath: None,
            fitfail: String::new(),
            unifytrial: false,
            foreign_returns: false,
            castalts: HashMap::new(),
            casttyped: HashSet::new(),
            builtinfallback: HashSet::new(),
            castverdicts: Vec::new(),
            lastcallrets: Vec::new(),
            become_call: None,
            become_ops: HashSet::new(),
            litchecks: Vec::new(),
            litrecord: true,
            contextualfloats: HashSet::new(),
            region_want: None,
            redo: None,
            discovered: HashMap::new(),
            threadedclasses: HashMap::new(),
            read_refs: Default::default(),
            deferbodies: 0,
            defermentions: HashMap::new(),
            callorder: CallOrder::new(),
            replay: Replay::new(),
            storeevents: Vec::new(),
            stores_by_container: HashMap::new(),
            fitnode: None,
            madestores: Vec::new(),
            classuses: HashMap::new(),
            globalshrinks: Vec::new(),
            cur: BodyState::default(),
            outerbodies: Vec::new(),
            growconflicts: Vec::new(),
            namedoutside: HashMap::new(),
            specuses: HashMap::new(),
            nested_by_name: HashMap::new(),
            itemerrors: HashSet::new(),
            failedglobals: HashSet::new(),
            pointee_errors: Vec::new(),
            pending_locals: HashSet::new(),
            local_type_names: HashMap::new(),
            dump_written: false,
            catch: CatchState::default(),
        };

        let mut globalindex = 0usize;
        let globals = tc.ast.globals.clone();
        for g in globals {
            let line = tc.ast.nodes[g].line;
            let reusable = tc.ast.nodes[g].reusable;
            let (names, is_var) = match &tc.ast.nodes[g].kind {
                NodeKind::VarDecl { names, is_var, .. } => (names.clone(), *is_var),
                _ => continue,
            };
            let mut defs = Vec::with_capacity(names.len());
            for name in names {
                let vd = tc.ast.new_var_def(name, line);
                tc.ast.vardefs[vd].decl = Some(g);
                tc.ast.vardefs[vd].is_var = is_var;
                tc.ast.vardefs[vd].is_global = true;
                tc.ast.vardefs[vd].global_index = globalindex;
                globalindex += 1;
                tc.ast.vardefs[vd].reusable = reusable;
                defs.push(vd);
            }
            tc.ast.nodes[g].defs = defs;
        }

        let init_ok = tc.check_root(
            |tc| {
                tc.mark_global_constant_scopes();
                tc.resolve_pools();
                tc.resolve_index_types();
                tc.no_root_struct_pads();
                for st in 0..tc.ast.structs.len() {
                    if tc.ast.structs[st].generics.is_empty() && !tc.ast.structs[st].unknown {
                        let sline = tc.ast.structs[st].line;
                        let sty = tc.ast.struct_of(st, Vec::new(), sline);
                        tc.get_struct_inst(sty);
                    }
                }
                for en in 0..tc.ast.enums.len() {
                    if tc.ast.enums[en].generics.is_empty() {
                        let eline = tc.ast.enums[en].line;
                        let ety = tc.ast.enum_of(en, Vec::new(), true, eline);
                        tc.get_enum_inst(ety);
                    }
                }
                for sf in 0..tc.ast.functions.len() {
                    if tc.ast.functions[sf].broken {
                        continue;
                    }
                    let params = tc.ast.functions[sf].params.clone();
                    let rets = tc.ast.functions[sf].rets.clone();
                    let generics = tc.ast.functions[sf].generics.clone();
                    tc.signature_names(&params, &rets, &generics);
                    tc.no_variant_format_hook(sf);
                }
                for st in 0..tc.ast.structs.len() {
                    let fields = tc.ast.structs[st].fields.clone();
                    let generics = tc.ast.structs[st].generics.clone();
                    for fld in fields {
                        if let Some(fty) = fld.ty {
                            tc.type_param_sizes(fty, &generics);
                        }
                    }
                }
                for en in 0..tc.ast.enums.len() {
                    let variants = tc.ast.enums[en].variants.clone();
                    let generics = tc.ast.enums[en].generics.clone();
                    for v in variants {
                        for fld in v.fields {
                            if let Some(fty) = fld.ty {
                                tc.type_param_sizes(fty, &generics);
                            }
                        }
                    }
                }
            },
            true,
        );
        if init_ok {
            tc.check_roots();
        }
        tc
    }

    pub fn check_roots(&mut self) {
        let globals = self.ast.globals.clone();
        for g in globals {
            let ok = self.check_root(|tc| tc.check_var_decl(g, true), true);
            let defs = self.ast.nodes[g].defs.clone();
            if ok {
                for d in defs {
                    self.ast.vardefs[d].assigned = true;
                    self.ast.vardefs[d].maybe_assigned = true;
                }
            } else {
                for d in defs {
                    self.failedglobals.insert(d);
                }
            }
        }
        if !self.check_root(|tc| tc.validate_named_components(), true) {
            return;
        }
        let n_types = self.ast.types.len();
        for tid in 0..n_types {
            let is_pool_ref = match &self.ast.types[tid].kind {
                TypeKind::Ref { sub, pool, .. } => pool.is_some() && !self.has_generics(*sub),
                _ => false,
            };
            if is_pool_ref {
                self.check_root(|tc| tc.validate_pool(tid), true);
            }
            if self.ast.types[tid].is_index_t() {
                self.check_root(|tc| tc.validate_index_type(tid), true);
            }
        }
        let mainsf = self.ast.main_function();
        if mainsf.is_none() && !self.library && !(self.nomain && !self.ast.declares_main()) {
            let mut d = Diagnostic::default();
            // At the declaration of a namespaced main, if there is one.
            if let Some(f) = self
                .ast
                .functions
                .iter()
                .position(|f| !f.is_nested && f.name == "main" && f.line.file_idx == 0)
            {
                let at = (self.ast.surface.program_at.get(&f).copied())
                    .unwrap_or(self.ast.functions[f].line);
                d.file_idx = at.file_idx;
                d.line = at.line;
                d.col = at.col;
            }
            d.message = "a program needs exactly one global program main".to_string();
            d.text = d.message.clone();
            self.ast.report(d);
            return;
        }
        if let Some(msf) = mainsf
            && !self.ast.functions[msf].broken_sig
        {
            self.check_root(
                |tc| {
                    let f = &tc.ast.functions[msf];
                    let i64_ret = f.rets.len() == 1
                        && matches!(
                            tc.ast.types[f.rets[0]].kind,
                            TypeKind::PrimInt(IntStorage::I64)
                        );
                    if !f.params.is_empty() || (f.has_rets && !i64_ret) || !f.generics.is_empty() {
                        let l = f.line;
                        tc.error_line(l, "program main's result is () or i64 (language §11.3)");
                    }
                    let l = f.line;
                    let mainspec = tc.ast.new_fn_spec(msf);
                    tc.ast.functions[msf].specs.push(mainspec);
                    tc.check_spec_body(mainspec, None, l, None);
                },
                true,
            );
        }
        let mut i = self.ast.functions.len();
        for sf in self.unreached_order() {
            self.check_root(|tc| tc.check_unreached(sf), true);
        }
        // Functions the checks above declared.
        while i < self.ast.functions.len() {
            self.check_root(|tc| tc.check_unreached(i), true);
            i += 1;
        }
        self.check_decl_defaults();
        let mut exportcount = 0;
        for sf in 0..self.ast.functions.len() {
            if !self.ast.functions[sf].is_export {
                continue;
            }
            exportcount += 1;
            self.check_root(|tc| tc.check_export(sf), true);
        }
        if self.library && exportcount == 0 {
            let mut d = Diagnostic::default();
            d.message = "--header requires at least one export fn".to_string();
            d.text = d.message.clone();
            self.ast.report(d);
            return;
        }
        self.check_root(|tc| tc.check_global_shrinks(), true);
        self.check_root(|tc| tc.settle_param_root_exactness(), true);
        self.check_root(|tc| tc.resolve_grow_conflicts(), true);
        self.check_root(|tc| tc.verify_literals(), true);
        self.check_root(|tc| tc.report_redundant_casts(), true);
        self.check_root(|tc| tc.check_defers(), true);
        if self.ast.diagnostics.is_empty() {
            for (l, m) in std::mem::take(&mut self.pointee_errors) {
                self.check_root(|tc| tc.error_line(l, m), true);
            }
        }
    }
}

pub fn typecheck_program(ast: &mut Ast, unlowered: &Ast, library: bool, nomain: bool) {
    // A call cycle (§7.8) is found while checking, but what a function's callers
    // may assume depends on it being in one. So check again from the parsed
    // program, with the cycles found so far marked, until no new one appears.
    let n = ast.functions.len();
    let identities: Vec<_> = ast
        .functions
        .iter()
        .map(|f| (f.ns.clone(), f.name.clone(), f.line))
        .collect();
    let mut known = vec![false; n];
    calls_cycle::premark_recursive_fns(ast, &mut known);
    let time_passes = std::env::var_os("HONK0_TIME").is_some();
    let mut pass_num = 0usize;
    loop {
        pass_num += 1;
        let t0 = std::time::Instant::now();
        let _tc = TypeCheck::new(ast, library, nomain);
        if time_passes {
            eprintln!(
                "  typecheck pass {}: {:.1} ms",
                pass_num,
                t0.elapsed().as_secs_f64() * 1000.0
            );
        }
        // Check again only if something read a function as not recursive
        // that this pass then found recursive: otherwise every read saw what
        // the next pass would see, and it would decide the same.
        let mut grew = false;
        for (f, k) in known.iter_mut().enumerate() {
            if ast.functions[f].is_rec && !*k {
                *k = true;
                if ast.functions[f].nonrec_read.get() {
                    grew = true;
                }
            }
        }
        if !grew {
            // A temporary a const reference names keeps its value's type;
            // the call materializes it (§9.2).
            for &t in &ast.surface.temp_refs.clone() {
                if let Some(et) = ast.nodes[t].expr_type
                    && let TypeKind::Ref { sub, .. } = ast.types[et].kind
                {
                    ast.nodes[t].expr_type = Some(sub);
                }
            }
            resources::check(ast);
            return;
        }
        // Retain the smaller parsed program rather than a second copy of all
        // effect-specialized bodies throughout checking. Recreate those bodies
        // only when discovering a cycle actually requires another pass.
        *ast = unlowered.clone();
        crate::erase_proofs::erase_proofs(ast);
        crate::lower_effects::lower_effects(ast);
        if !ast.diagnostics.is_empty() {
            return;
        }
        assert_eq!(
            ast.functions.len(),
            n,
            "effect replay changed function count"
        );
        for (f, &k) in known.iter().enumerate() {
            let sf = &mut ast.functions[f];
            assert_eq!(
                (&sf.ns, &sf.name, sf.line),
                (&identities[f].0, &identities[f].1, identities[f].2),
                "effect replay changed function identity"
            );
            sf.is_rec = k;
        }
    }
}
