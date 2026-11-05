use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::run_children;
use crate::token::ArrayKind;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn allow_named_result(&mut self, id_node: NodeId, t: TypeId) -> bool {
        let fr = self.frames.last().unwrap();
        let Some(spec) = fr.spec else { return false };
        if fr.sf.is_none() || fr.isfunval || fr.isdefault {
            return false;
        }
        let Some(body) = self.ast.fnspecs[spec].body else {
            return false;
        };
        let Some(vd) = self.ast.nodes[id_node].vdef else {
            return false;
        };
        let Some(ct) = self.ast.vardefs[vd].ty else {
            return false;
        };
        if (self.ast.fnspecs[spec].rets_known && self.ast.fnspecs[spec].rets.len() != 1)
            || self.class_of(t) == SizeClass::Fixed
        {
            return false;
        }
        let mut top = false;
        if let NodeKind::Block { stmts, .. } = &self.ast.nodes[body].kind {
            for &st in stmts {
                if matches!(self.ast.nodes[st].kind, NodeKind::VarDecl { .. })
                    && self.ast.nodes[st].defs.as_slice() == [vd]
                {
                    top = true;
                    break;
                }
            }
        }
        if !top {
            return false;
        }
        let is_grow_or_gs = matches!(
            self.ast.types[ct].kind,
            TypeKind::Array {
                akind: ArrayKind::Grow | ArrayKind::GrowShrink,
                ..
            }
        );
        let mut types_match = self.type_eq(ct, t);
        if !types_match
            && is_grow_or_gs
            && let (
                TypeKind::Array { sub: csub, .. },
                TypeKind::Array {
                    akind: ArrayKind::Var,
                    sub: tsub,
                    ..
                },
            ) = (&self.ast.types[ct].kind, &self.ast.types[t].kind)
            && self.type_eq(*csub, *tsub)
        {
            types_match = true;
        }
        if !types_match || !self.named_result_keeps_links(ct) {
            return false;
        }
        self.namedresultuses.push(NamedResultUse {
            spec,
            at: id_node,
            var: vd,
        });
        true
    }

    pub fn named_result_of(&mut self, spec: FnSpecId) -> Option<VarDefId> {
        let body = self.ast.fnspecs[spec].body?;
        let mut top = HashSet::new();
        if let NodeKind::Block { stmts, .. } = &self.ast.nodes[body].kind {
            for &st in stmts {
                if matches!(self.ast.nodes[st].kind, NodeKind::VarDecl { .. })
                    && self.ast.nodes[st].defs.len() == 1
                {
                    top.insert(self.ast.nodes[st].defs[0]);
                }
            }
        }
        let mut cand = None;
        let mut ok = true;
        let consider = |ast: &Ast, v: NodeId, cand: &mut Option<VarDefId>, ok: &mut bool| {
            if !*ok {
                return;
            }
            if let NodeKind::Ident { .. } = ast.nodes[v].kind
                && let Some(vd) = ast.nodes[v].vdef
                && top.contains(&vd)
                && (cand.is_none() || *cand == Some(vd))
            {
                *cand = Some(vd);
                return;
            }
            *ok = false;
        };
        let sf = self.ast.fnspecs[spec].sf;
        let mut walk_stack = vec![body];
        while let Some(n) = walk_stack.pop() {
            if !ok {
                break;
            }
            if let NodeKind::Return { vals, .. } = &self.ast.nodes[n].kind {
                let target = self.ast.nodes[n].target;
                if target == Some(sf) || target.is_none() {
                    if vals.len() != 1 {
                        ok = false;
                    } else {
                        consider(self.ast, vals[0], &mut cand, &mut ok);
                    }
                }
            }
            run_children(self.ast, n, |child| walk_stack.push(child));
        }
        if let NodeKind::Block { tail: Some(t), .. } = self.ast.nodes[body].kind {
            let is_void = self.ast.nodes[t]
                .expr_type
                .is_some_and(|et| matches!(self.ast.types[et].kind, TypeKind::Void));
            if !is_void {
                consider(self.ast, t, &mut cand, &mut ok);
            }
        }
        if ok { cand } else { None }
    }

    pub fn check_named_result_uses(&mut self, spec: FnSpecId) {
        let mut named = None;
        let mut found = false;
        let mut i = 0;
        while i < self.namedresultuses.len() {
            if self.namedresultuses[i].spec != spec {
                i += 1;
                continue;
            }
            let u = self.namedresultuses.remove(i);
            if !found {
                named = self.named_result_of(spec);
                found = true;
            }
            if named != Some(u.var) {
                let vty = self.ast.vardefs[u.var].ty.unwrap();
                let ts = self.type_str(vty);
                let vname = self.ast.vardefs[u.var].name.clone();
                let sf_name = self.ast.functions[self.ast.fnspecs[spec].sf].name.clone();
                self.error(u.at, format!("copying a value of type {ts}, which contains self-relative references, is not supported: {vname} is built where the result goes only where every return of {sf_name} gives it (§7.3); construct it in place"));
            }
            self.ast.fnspecs[spec].rel_named_result = true;
        }
    }

    pub fn self_rel_pointees(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        match &self.ast.types[t].kind.clone() {
            TypeKind::Ref { sub, .. } => {
                if crate::ast::types::is_self_rel_ref(&self.ast.types[t]) {
                    out.push(self.load_type(*sub));
                }
            }
            TypeKind::Array { sub, .. } => {
                let sub = *sub;
                self.self_rel_pointees(sub, out);
            }
            _ => self.each_field(t, |tc, ft| tc.self_rel_pointees(ft, out)),
        }
    }

    pub fn named_result_keeps_links(&mut self, t: TypeId) -> bool {
        let mut head = Vec::new();
        let mut tail = t;
        while matches!(self.ast.types[tail].kind, TypeKind::Struct { .. })
            && self.class_of(tail) == SizeClass::Resizable
        {
            let mut fts = Vec::new();
            self.each_field(tail, |_tc, ft| fts.push(ft));
            if fts.is_empty() {
                break;
            }
            head.extend(&fts[..fts.len() - 1]);
            tail = *fts.last().unwrap();
        }
        if !matches!(self.ast.types[tail].kind, TypeKind::Array { .. })
            && self.class_of(tail) == SizeClass::Resizable
        {
            return false;
        }
        let mut pointees = Vec::new();
        self.self_rel_pointees(tail, &mut pointees);
        for &h in &head {
            if self.has_rel_ref_t(h, false) {
                return false;
            }
            for &p in &pointees {
                if self.can_contain(h, p) {
                    return false;
                }
            }
        }
        true
    }
}
