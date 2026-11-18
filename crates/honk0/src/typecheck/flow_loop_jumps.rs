use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_break(&mut self, b: NodeId) {
        let si = self.find_break_scope_raw(false);
        if si == -2 {
            self.error(b, "break cannot cross a const for expansion boundary");
        }
        if si == -3 {
            self.jump_leaves_defer(b, "break");
        }
        if si < 0 {
            self.error(b, "break outside of a loop or block");
        }
        let si = si as usize;

        let b_val = match self.ast.nodes[b].kind {
            NodeKind::Break(val) => val,
            _ => unreachable!(),
        };

        if let Some(val_node) = b_val {
            let sc_node = self.scopes[si].node;
            let ok_target = sc_node.is_some_and(|sn| {
                matches!(
                    self.ast.nodes[sn].kind,
                    NodeKind::LoopExpr { .. } | NodeKind::EarlyBlock(_)
                )
            });
            if !ok_target {
                self.error(b, "break with a value exits loop/block only");
            }
            if self.scopes[si].valuelessbreak {
                self.error(b, "this construct mixes valueless and valued breaks");
            }
            let be = self.scopes[si].breakexpected;
            let prior = self.scopes[si].breakvalue.clone();
            let agree = self.scopes[si].breaktype.is_some()
                && !prior.joinslice
                && !prior.litint
                && !prior.litfloat
                && !self.is_untyped_empty_array(prior.ty)
                && !(self.scopes[si].onjoinpath
                    && prior
                        .ty
                        .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Array { .. })));
            let expected = if agree { prior.ty } else { be };
            let unstored = agree
                && self.copies_branch(be)
                && expected.is_some_and(|et| self.is_ref_or_slice(et));

            let onargpath = self.scopes[si].onargpath;
            let onjoinpath = self.scopes[si].onjoinpath;
            let inret = self.scopes[si].inreturn;
            let bdest = self.scopes[si].breakdest.clone();

            let saved_argpath = self.argpath;
            let saved_joinpath = self.joinpath;
            let saved_inreturn = self.inreturn;
            let saved_curdst = std::mem::replace(
                &mut self.curdst,
                if unstored { Dest::default() } else { bdest },
            );
            self.argpath = if onargpath { Some(val_node) } else { None };
            self.joinpath = if onjoinpath { Some(val_node) } else { None };
            self.inreturn = inret;

            let mut v_node = val_node;
            let v = self.check_value(&mut v_node, expected, false, self.copies_branch(be), false);
            if let NodeKind::Break(ref mut opt_val) = self.ast.nodes[b].kind {
                *opt_val = Some(v_node);
            }

            self.argpath = saved_argpath;
            self.joinpath = saved_joinpath;
            self.inreturn = saved_inreturn;
            self.curdst = saved_curdst;

            let (litint, litlo, lithi, nonneg) = match Self::int_consts(&v) {
                Some((lo, hi)) => (true, lo, hi, lo >= 0),
                None => (false, 0, 0, false),
            };
            let mut exit = Val {
                prov: v.prov.clone(),
                ty: v.ty,
                litint,
                litlo: if v.litelems { v.litlo } else { litlo },
                lithi: if v.litelems { v.lithi } else { lithi },
                nonneg,
                litfloat: self.lit_float(&v),
                constfrom: v.constfrom,
                isnull: v.isnull,
                emptyarr: v.emptyarr,
                fresharray: v.fresharray,
                emptybranches: v.emptybranches,
                litelems: v.litelems,
                contents: v.contents.clone(),
                ..Default::default()
            };
            exit.holderset = v.holderset;
            exit.holderfrom = v.holderfrom;
            exit.storagebranches = v.storagebranches;
            exit.isvarint = v.isvarint;
            exit.implicitcopy = v.implicitcopy;
            exit.refcopies = v.refcopies.clone();
            exit.joinslice = v.joinslice;
            exit.joinhasslice = v.joinhasslice;
            exit.joinat = v.joinat;
            exit.joina = v.joina;
            exit.joinb = v.joinb;
            exit.fnv = v.fnv.clone();

            if v.emptyarr && !onjoinpath && !onargpath {
                self.error(val_node, "cannot infer array element type");
            }
            let sc_onjoinpath = self.scopes[si].onjoinpath;
            let has_breaktype = self.scopes[si].breaktype.is_some();
            let prev_breakvalue = self.scopes[si].breakvalue.clone();
            self.scopes[si].breakvalue = self.join_branches(
                (&prev_breakvalue, has_breaktype),
                (&exit, true),
                b,
                true,
                sc_onjoinpath,
            );
            if self.scopes[si].breaktype.is_none() {
                self.scopes[si].breaktype = v.ty;
            }
            if let Some(sn) = self.scopes[si].node {
                self.ast.nodes[sn].breaks.push(b);
            }
        } else {
            if self.scopes[si].breaktype.is_some() {
                self.error(b, "this construct mixes valueless and valued breaks");
            }
            self.scopes[si].valuelessbreak = true;
        }
        self.note_break(si);
        self.reachable = false;
    }

    pub fn note_break(&mut self, si: usize) {
        self.scopes[si].hasbreak = true;
        if !self.reachable {
            return;
        }
        let saved = self.save_flow();
        let joined = if self.scopes[si].breakflows {
            let prev = self.scopes[si].breakflow.clone();
            self.join_flow(&prev, &saved)
        } else {
            saved
        };
        self.scopes[si].breakflow = joined;
        self.scopes[si].breakflows = true;
    }

    pub fn join_break_flow(&mut self, sc: &Scope, ownexit: bool) {
        if !sc.breakflows {
            return;
        }
        if ownexit {
            let saved = self.save_flow();
            self.merge_flow(&saved, &sc.breakflow);
        } else {
            self.restore_flow(&sc.breakflow);
        }
    }

    pub fn check_continue(&mut self, n: NodeId) {
        let si = self.find_break_scope_raw(true);
        if si == -2 {
            self.error(n, "continue cannot cross a const for expansion boundary");
        }
        if si == -3 {
            self.jump_leaves_defer(n, "continue");
        }
        if si < 0 {
            self.error(n, "continue outside of a loop");
        }
        let si = si as usize;
        let saved = self.save_flow();
        let joined = if self.scopes[si].backedges {
            let prev = self.scopes[si].backedge.clone();
            self.join_flow(&prev, &saved)
        } else {
            saved
        };
        self.scopes[si].backedge = joined;
        self.scopes[si].backedges = true;
        self.reachable = false;
    }
}
