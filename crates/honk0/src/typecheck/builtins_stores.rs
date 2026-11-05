use super::state::*;
use crate::ast::*;
use crate::diag::Line;

pub struct StoreRecordQuery<'a> {
    pub container: VarDefId,
    pub roots: &'a Roots,
    pub byteview: bool,
    pub pointee: Option<TypeId>,
    pub src: Option<VarDefId>,
    pub reached: Option<TypeId>,
    pub bound: bool,
    pub slot: bool,
    pub sliceref: bool,
}

impl<'a> TypeCheck<'a> {
    pub fn record_store(
        &mut self,
        container: VarDefId,
        roots: &Roots,
        byteview: bool,
        (pointee, src, reached): (Option<TypeId>, Option<VarDefId>, Option<TypeId>),
        (bound, slot, sliceref): (bool, bool, bool),
    ) {
        self.record_store_query(StoreRecordQuery {
            container,
            roots,
            byteview,
            pointee,
            src,
            reached,
            bound,
            slot,
            sliceref,
        });
    }

    pub fn record_store_query(&mut self, q: StoreRecordQuery<'_>) {
        let container = q.container;
        let roots = q.roots;
        let byteview = q.byteview;
        let pointee = q.pointee;
        let src = q.src;
        let reached = q.reached;
        let bound = q.bound;
        let slot = q.slot;
        let sliceref = q.sliceref;
        if src == Some(container) {
            self.drop_kills(Some(container));
            return;
        }
        let holds = self.ast.vardefs[container].ty.is_some_and(|ct| {
            !self.ast.types[ct].is_ref_or_slice()
                || self.ast.vardefs[container].component_owner.is_some()
        });
        self.ast.vardefs[container].content_byte_view |= byteview;
        if roots.unknown {
            self.drop_kills(Some(container));
        }
        if holds && roots.unknown {
            self.ast.vardefs[container].contents.unknown = true;
        }
        let alts = roots.alts.clone();
        for a in &alts {
            let from = if a.classread { a.root } else { a.from };
            if !a.exact && from == Some(container) && !bound {
                self.drop_kills(Some(container));
                continue;
            }
            let copied = self.store_source(src);
            let mut e_src = copied;
            if e_src.is_none() && !a.exact {
                e_src = self.store_source(from);
            }
            let class_read = self.is_class_root(e_src) && (copied.is_some() || a.classread);
            let at_line = self
                .fitnode
                .map_or(Line::default(), |fn_id| self.ast.nodes[fn_id].line);
            let e = StoreEvent {
                container: Some(container),
                root: a.root,
                src: e_src,
                exact: a.exact,
                pointee: if byteview { None } else { pointee },
                byte_view: byteview,
                at: at_line,
                reached,
                bound,
                slot,
                slice_ref: sliceref,
                class_read,
            };
            self.add_store_event(e);
            if holds {
                self.add_contents(container, a, class_read, e_src);
            }
        }
    }

    pub fn class_arg_roots(&mut self, pt: TypeId, v: &Val) -> Roots {
        if self.ast.types[pt].is_ref_or_slice() {
            v.prov.roots.clone()
        } else {
            self.contents_of(v)
        }
    }

    pub fn note_class_uses(&mut self, spec: FnSpecId, argvals: &[Val]) {
        let fnspec = &self.ast.fnspecs[spec];
        let num_params = fnspec
            .params
            .len()
            .min(argvals.len())
            .min(fnspec.arg_types.len());
        for (p, arg) in argvals.iter().enumerate().take(num_params) {
            if let Some(vr) = self.view_class_of(spec, p) {
                let u = ClassUse {
                    roots: arg.held.roots.clone(),
                    byteview: arg.held.byte_view,
                    src: None,
                };
                self.note_class_use(vr, u);
            }
            let p_vd = self.ast.fnspecs[spec].params[p];
            let cr = self.ast.vardefs[p_vd]
                .ref_prov
                .roots
                .root(&self.ast.vardefs);
            if !self.is_class_root(cr) {
                continue;
            }
            let cr_id = cr.unwrap();
            let pt = self.ast.fnspecs[spec].arg_types[p];
            let is_rs = self.ast.types[pt].is_ref_or_slice();
            let mut u = ClassUse {
                roots: self.class_arg_roots(pt, arg),
                byteview: arg.byte_view,
                src: None,
            };
            if !is_rs && !self.is_temp(arg.holderfrom) {
                u.src = arg.holderfrom;
            }
            self.note_class_use(cr_id, u.clone());
            let comps = self.ast.vardefs[cr_id].components.clone();
            for c_vd in comps {
                let base_t = self.ast.vardefs[c_vd].component_base.unwrap_or(0);
                let fld = self.ast.vardefs[c_vd].component_field;
                let projected = ClassUse {
                    roots: self.project_roots(&u.roots, base_t, fld),
                    byteview: u.byteview,
                    src: u.src,
                };
                self.note_class_use(c_vd, projected);
            }
        }
    }

    pub fn note_class_use(&mut self, cr: VarDefId, u: ClassUse) {
        let uses = self.classuses.entry(cr).or_default();
        if !uses.iter().any(|o| {
            o.src == u.src
                && o.byteview == u.byteview
                && o.roots.same(&u.roots, CompareMode::GlobalReach)
        }) {
            uses.push(u);
        }
    }

    pub fn note_global_binding(
        &mut self,
        gd: VarDefId,
        roots: &Roots,
        byteview: bool,
        pointee: Option<TypeId>,
        at: Line,
    ) {
        for a in &roots.alts {
            let mut src = None;
            if !a.exact && a.from != Some(gd) {
                src = self.store_source(a.from);
            }
            let e = StoreEvent {
                container: Some(gd),
                root: a.root,
                src,
                exact: a.exact,
                pointee: if byteview { None } else { pointee },
                byte_view: byteview,
                at,
                reached: None,
                bound: false,
                slot: false,
                slice_ref: false,
                class_read: false,
            };
            self.madestores.push(e);
        }
    }

    pub fn thread_index_error(&mut self, at: NodeId, t: TypeId) -> ! {
        let ts = self.type_str(t);
        self.error(
            at,
            format!("{ts} cannot pass between threads: it holds an index type, and each thread program's copy of the array it names grows on its own (§3.11)"),
        )
    }

    pub fn note_global_shrink(
        &mut self,
        at: NodeId,
        prefix: &str,
        vd: VarDefId,
        bound: Option<TypeId>,
    ) {
        let shrinks: Vec<(VarDefId, Option<TypeId>)> = self
            .globalshrinks
            .iter()
            .map(|gs| (gs.arr, gs.bound))
            .collect();
        for (arr, gs_bound) in shrinks {
            if arr == vd
                && gs_bound.is_none() == bound.is_none()
                && (bound.is_none() || self.type_eq(gs_bound.unwrap(), bound.unwrap()))
            {
                return;
            }
        }
        let at_line = self.ast.nodes[at].line;
        let chain = self.chain("");
        self.globalshrinks.push(GlobalShrink {
            arr: vd,
            bound,
            at: at_line,
            prefix: prefix.to_string(),
            chain,
        });
    }
}
