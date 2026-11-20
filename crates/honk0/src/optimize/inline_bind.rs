use crate::ast::*;
use crate::diag::Line;
use crate::optimize::state::*;

impl Inliner {
    pub fn at_call_site(&mut self, opt: &Optimizer, c: NodeId) {
        let src_sf = opt.ast.fnspecs[self.src].sf;
        let src_file = opt.ast.functions[src_sf].line.file_idx;
        let call_file = opt.ast.nodes[c].line.file_idx;
        let dst_checkfree = self
            .dst
            .is_some_and(|dst| opt.ast.functions[opt.ast.fnspecs[dst].sf].checkfree);
        self.at_site =
            opt.ast.stdlib_file(src_file) && !opt.ast.stdlib_file(call_file) && !dst_checkfree;
        self.site = opt.ast.nodes[c].line;
    }

    pub fn remap(&mut self, opt: &mut Optimizer, v: VarDefId) -> VarDefId {
        if opt.ast.vardefs[v].owner_spec != Some(self.src) {
            return self.outer.get(&v).copied().unwrap_or(v);
        }
        if let Some(&nv) = self.vmap.get(&v) {
            return nv;
        }
        let mut new_v = opt.ast.vardefs[v].clone();
        new_v.owner_spec = self.dst;
        new_v.is_param = false;
        new_v.captured = self.keep_captured && new_v.captured;
        let nv = opt.ast.vardefs.len();
        opt.ast.vardefs.push(new_v);
        self.vmap.insert(v, nv);

        let co = opt.ast.vardefs[v].component_owner;
        opt.ast.vardefs[nv].component_owner = co.and_then(|id| self.remap_opt(opt, Some(id)));
        let comps = opt.ast.vardefs[v].components.clone();
        opt.ast.vardefs[nv].components = comps.into_iter().map(|c| self.remap(opt, c)).collect();
        if let Some(fact) = opt.facts.get(&v).copied() {
            opt.facts.insert(nv, fact);
        }
        nv
    }

    pub fn remap_opt(&mut self, opt: &mut Optimizer, v: Option<VarDefId>) -> Option<VarDefId> {
        v.map(|vid| self.remap(opt, vid))
    }

    pub fn remap_free_vars(&mut self, opt: &mut Optimizer, from: NodeId, to: NodeId) {
        let from_remap = opt.ast.nodes[from]
            .call_info
            .as_ref()
            .map(|ci| ci.fv_remap.clone())
            .unwrap_or_default();
        let mut additions: Vec<(VarDefId, VarDefId)> = from_remap
            .into_iter()
            .map(|(v, p2)| (v, self.remap(opt, p2)))
            .collect();
        for (&k, &v) in &self.vmap {
            if opt.ast.vardefs[k].captured {
                additions.push((k, v));
            }
        }
        for (&k, &v) in &self.outer {
            additions.push((k, v));
        }
        if let Some(ci) = opt.ast.nodes[to].call_info.as_mut() {
            for (v, nv) in additions {
                if v != nv && !ci.fv_remap.iter().any(|(x, _)| *x == v) {
                    ci.fv_remap.push((v, nv));
                }
            }
        }
    }

    pub fn bind_arg(
        &mut self,
        opt: &mut Optimizer,
        pv: VarDefId,
        arg: NodeId,
        ln: Line,
    ) -> Option<NodeId> {
        if Optimizer::as_literal(opt.ast, arg).is_some()
            && Optimizer::unwritten(opt.ast, &opt.facts, pv)
            && !(self.keep_captured && opt.ast.vardefs[pv].captured)
        {
            self.subst.insert(pv, arg);
            return None;
        }
        let remapped = self.remap(opt, pv);
        let vd = opt.ast.new_node(
            NodeKind::VarDecl {
                is_var: opt.ast.vardefs[pv].is_var,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![opt.ast.vardefs[pv].name.clone()],
                ns: String::new(),
                ty: None,
                inits: vec![arg],
                doc: String::new(),
            },
            ln,
        );
        opt.ast.nodes[vd].defs = vec![remapped].into();
        opt.ast.nodes[vd].expr_type = Some(opt.ast.void_type);
        Some(vd)
    }

    pub fn finish(&mut self, opt: &mut Optimizer) {
        let nested = std::mem::take(&mut self.nested_copies);
        for (from, to) in nested {
            self.remap_free_vars(opt, from, to);
        }
        self.remap_provenance(opt);
    }

    pub fn remap_provenance(&mut self, opt: &mut Optimizer) {
        for (&first, &nv) in &self.vmap {
            if nv == first {
                continue;
            }
            let remap = |r: &mut Option<VarDefId>| {
                if let Some(id) = *r
                    && let Some(&m) = self.vmap.get(&id)
                {
                    *r = Some(m);
                }
            };
            for a in &mut opt.ast.vardefs[nv].ref_prov.alts {
                remap(&mut a.root);
                remap(&mut a.from);
            }
            for a in &mut opt.ast.vardefs[nv].contents.alts {
                remap(&mut a.root);
                remap(&mut a.from);
            }
        }
    }
}
