//! Indexes that need no bounds check by their index's type or value
//! (language §3.11, §3.3), beside judge_cond's term judgment.
use crate::ast::*;
use crate::builtins::BuiltinKind;

use super::state::*;

impl<'a> Bce<'a> {
    /// Whether index node ix needs no check by its index's type (§3.11: an
    /// `I in a` is below a.len, and indexing a with it needs no check): the
    /// index is of an index (not bound) type of pool a, and the indexed
    /// array is a's storage itself, named or reached through a reference
    /// rooted exactly at it, of a's grow-only array type (no element or
    /// field of it has that type). §10.5: values of `I in a` are statically
    /// bounded by `a.len` because `a` never shrinks.
    pub fn index_by_pool_type(&mut self, ix: NodeId) -> bool {
        let (obj, idx) = match self.ast.nodes[ix].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return false,
        };
        let Some(it) = self.ast.nodes[idx].expr_type else {
            return false;
        };
        let te = &self.ast.types[it];
        if !te.is_index_t() {
            return false;
        }
        let Some(ti) = te.ix.as_ref() else {
            return false;
        };
        if ti.upto {
            return false;
        }
        let Some(arr) = ti.arr else { return false };
        let Some(pid) = self.ix_pid.get(&arr).copied().filter(|&p| p >= 0) else {
            return false;
        };
        let mut at = self.ast.nodes[obj].expr_type;
        if let Some(a) = at
            && self.ast.types[a].is_plain_ref()
        {
            at = self.ast.types[a].ref_sub();
        }
        let Some(at) = at else { return false };
        if !matches!(
            self.ast.types[at].kind,
            TypeKind::Array {
                akind: ArrayKind::Grow,
                ..
            }
        ) {
            return false;
        }
        if self.place_of(obj, None, None, None) == pid {
            return true;
        }
        if !matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
            return false;
        }
        let Some(ov) = self.ast.nodes[obj].vdef else {
            return false;
        };
        let roots = &self.ast.vardefs[ov].ref_prov.roots;
        if !roots.exact() {
            return false;
        }
        let r = roots.root(&self.ast.vardefs);
        r.is_some() && self.place_of_var(r) == pid
    }

    /// Whether index node ix's index is `a.index_of(r)` of the array a it
    /// indexes (§3.3: `(addr - base) / elemsize` of an r rooted at a
    /// exactly, so an element's index, below a.len; nothing runs between it
    /// and the indexing that could shrink a).
    pub fn index_by_index_of(&mut self, ix: NodeId) -> bool {
        let (obj, idx) = match self.ast.nodes[ix].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return false,
        };
        if !matches!(self.ast.nodes[idx].kind, NodeKind::Call { .. }) {
            return false;
        }
        if self.ast.nodes[idx]
            .call_info
            .as_ref()
            .is_none_or(|ci| ci.builtin != BuiltinKind::IndexOf as i32)
        {
            return false;
        }
        let an = self.ast.arg_nodes(idx);
        let Some(&recv) = an.first() else {
            return false;
        };
        let p = self.place_of(obj, None, None, None);
        p >= 0 && p == self.place_of(recv, None, None, None)
    }
}
