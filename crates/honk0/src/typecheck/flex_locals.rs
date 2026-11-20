//! `var x;` and `let x;` locals given only unconstrained integer constants
//! (`x = 1;`): typed `i64` until their first use, which gives them the
//! integer width it demands, if any (language §4.4, §3.1). Any other use
//! first, a write but a plain assignment of another such constant, or a
//! reference to it, keeps `i64`.
use crate::ast::*;
use crate::token::IntStorage;

use super::state::*;

/// A flex local, typed `i64` until its first use demands another integer
/// width (language §4.4): each assignment's value node and value, and the
/// one use read so far.
#[derive(Default)]
pub struct FlexLocal {
    pub values: Vec<(NodeId, Val)>,
    pub used: Option<NodeId>,
}

impl<'a> TypeCheck<'a> {
    /// An integer constant that adapts to the width its use demands (§3.1).
    pub fn unconstrained_int(v: &Val) -> bool {
        v.ck == ConstKind::Int || v.flexint || v.litint
    }

    /// Local `vd` is read at node `n` (`None`: written or referenced in
    /// place): a second use, or a write, keeps its type as it stands.
    pub fn note_flex_use(&mut self, vd: VarDefId, n: Option<NodeId>) {
        let Some(t) = self.ast.vardefs[vd].ty else {
            return;
        };
        let Some(f) = self.flex_locals.get_mut(&t) else {
            return;
        };
        match (n, f.used) {
            (Some(n), None) => f.used = Some(n),
            (Some(n), Some(u)) if n == u => {}
            _ => {
                self.flex_locals.remove(&t);
            }
        }
    }

    /// Value `v` of node `n` names a pending local still typed only by
    /// unconstrained constants and `dt` demands another integer width: if
    /// every value assigned so far fits `dt`, `dt` becomes its type.
    pub fn fix_flex_local(&mut self, v: &Val, n: NodeId, dt: TypeId) {
        let Some(t) = v.ty else {
            return;
        };
        if self.flex_locals.get(&t).is_none_or(|f| f.used != Some(n))
            || !matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. })
            || self.ast.nodes[n].vdef.and_then(|d| self.ast.vardefs[d].ty) != Some(t)
        {
            return;
        }
        let TypeKind::PrimInt(storage) = self.ast.types[dt].kind else {
            return;
        };
        if storage == IntStorage::Varint || self.ast.types[dt].ix.is_some() || self.type_eq(t, dt) {
            return;
        }
        let values = self.flex_locals.remove(&t).unwrap_or_default().values;
        let fits = values.iter().all(|(_, v)| {
            if v.flexint {
                Self::flex_fits(v, storage)
            } else if v.litint {
                Self::consts_fit(v, storage)
            } else {
                fits_int_storage(v.ival, v.uns, storage)
            }
        });
        if !fits {
            return;
        }
        let old = &self.ast.types[t];
        let (line, did, cq) = (old.line, old.detail_id, old.cq);
        self.ast.types[t] = self.ast.types[dt].clone();
        self.ast.types[t].line = line;
        self.ast.types[t].detail_id = did;
        self.ast.types[t].cq = cq;
        for (rhs, _) in values {
            self.retype_flex_int(rhs, t);
        }
    }
}
