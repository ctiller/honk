//! Where checks are judged under verified(abortfree), and what a kept one
//! says (language §10.5):
//! the array operations whose `Check::capacity` or `Check::range` is kept,
//! and an index named as written; and the storage a borrowed pool's
//! identity stands for (effects §3.7), which index types bound.

use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl Bce<'_> {
    /// The source each verified(abortfree) body covers, and each block
    /// literal one calls (proofs §4.1): checks kept there are judged.
    pub fn checkfree_spans(&mut self) {
        for sf_idx in 0..self.ast.functions.len() {
            let sf = &self.ast.functions[sf_idx];
            if !sf.checkfree {
                continue;
            }
            let Some(body) = sf.body else { continue };
            let file = sf.line.file_idx;
            let lo = sf.line.line;
            let mut hi = lo;
            let mut stack = vec![body];
            while let Some(curr) = stack.pop() {
                let n = &self.ast.nodes[curr];
                if n.line.file_idx == file {
                    hi = hi.max(n.line.line);
                }
                crate::clone::children(self.ast, curr, |ch| stack.push(ch));
            }
            self.checkfree_spans.push(Span {
                sf: sf_idx,
                file,
                lo: (lo, 0),
                hi: (hi, usize::MAX),
                block: false,
            });
        }
        for &(sf, lo, hi) in &self.ast.surface.checkfree_blocks {
            self.checkfree_spans.push(Span {
                sf,
                file: lo.file_idx,
                lo: (lo.line, lo.col),
                hi: (hi.line, hi.col),
                block: true,
            });
        }
    }

    /// The text of the index `idx` of the `obj[idx]` at `ix`: a literal
    /// the optimizer put there in place of a name is shown as the name
    /// written there, the text between the brackets (the diagnostic names
    /// what the program says).
    pub fn index_text(&self, ix: NodeId, obj: NodeId, idx: NodeId) -> String {
        let (n, o, i) = (
            &self.ast.nodes[ix],
            &self.ast.nodes[obj],
            &self.ast.nodes[idx],
        );
        let inside = |l: Line| {
            (l.line, l.col) >= (n.line.line, n.line.col)
                && (l.line, l.col) <= (n.end.line, n.end.col)
        };
        if matches!(i.kind, NodeKind::IntLit { .. })
            && !(i.line.file_idx == n.line.file_idx && inside(i.line))
            && n.line.line == n.end.line
            && o.end.line == n.line.line
            && o.end.file_idx == n.line.file_idx
            && let Some((_, src)) = self.ast.sources.get(n.line.file_idx)
            && let Some(text) = src.lines().nth(n.line.line.wrapping_sub(1))
            && let Some(w) = text.get(o.end.col + 1..n.end.col.wrapping_sub(1))
            && w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return w.to_string();
        }
        self.expr_text(idx)
    }

    /// Whether the receiver `rn` of a push or append is a limited array,
    /// whose capacity `Check::capacity` checks (language §9.3).
    pub(super) fn limited_recv(&self, rn: Option<NodeId>, recv_pid: i32) -> bool {
        if recv_pid >= 0 && self.places[recv_pid as usize].cap >= 0 {
            return true;
        }
        let Some(mut t) = rn.and_then(|r| self.ast.nodes[r].expr_type) else {
            return false;
        };
        while let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
            t = sub;
        }
        matches!(
            self.ast.types[t].kind,
            TypeKind::Array {
                akind: ArrayKind::Limited,
                ..
            }
        )
    }

    /// A `push`, `append`, `pop`, or `pop_n` check (`Check::capacity` or
    /// `Check::range`, language §9.3) kept at `n` in a verified(abortfree)
    /// body (§10.5): `why` with `{x}` for the receiver.
    pub fn kept_array_op(&mut self, n: NodeId, rn: Option<NodeId>, op: &str, why: &str) {
        if self.mode != Mode::Judge || self.probing {
            return;
        }
        let NodeKind::Call { callee, .. } = self.ast.nodes[n].kind else {
            return;
        };
        // Reported at the method's name, past the receiver and its `.`.
        let mut line = self.ast.nodes[n].line;
        if let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind {
            let end = self.ast.nodes[obj].end;
            if end.line == line.line && end.file_idx == line.file_idx {
                line.col = end.col + 2;
            }
        }
        if !self.in_checkfree_span(line) {
            return;
        }
        let x = rn.map(|r| self.expr_text(r)).unwrap_or_default();
        let why = why.replace("{x}", &x);
        self.kept_in_checkfree(line, &format!("{x}.{op} {why}"));
    }

    /// The storage each borrowed pool's global identity is bound to: the
    /// local `with` region entry binds (`let __iK_p__b = storage;`, effects
    /// §3.7). A pool bound to more than one storage maps to none.
    pub fn find_pool_storage(&mut self) {
        if self.ast.surface.borrowed_pools.is_empty() {
            return;
        }
        type Key = (VarDefId, Vec<i32>);
        let mut found: std::collections::BTreeMap<VarDefId, Option<(NodeId, Key)>> =
            std::collections::BTreeMap::new();
        for n in 0..self.ast.nodes.len() {
            let NodeKind::VarDecl { names, inits, .. } = &self.ast.nodes[n].kind else {
                continue;
            };
            let (Some(local), Some(&init)) = (names.first(), inits.first()) else {
                continue;
            };
            let Some(global) = self.ast.surface.borrowed_pools.get(local) else {
                continue;
            };
            let Some(gd) = self
                .ast
                .lookup_global(global, "")
                .and_then(|g| self.ast.nodes[g].defs.first().copied())
            else {
                continue;
            };
            // The region binds a reference to the storage (`&storage`).
            let init = match self.ast.nodes[init].kind {
                NodeKind::Unary {
                    op: crate::token::TType::BitAnd,
                    expr,
                } => expr,
                _ => init,
            };
            let Some(key) = self.storage_key(init) else {
                continue;
            };
            let e = found.entry(gd).or_insert(Some((init, key.clone())));
            if e.as_ref().is_some_and(|(_, k)| *k != key) {
                *e = None;
            }
        }
        self.pool_storage = found
            .into_iter()
            .filter_map(|(g, s)| s.map(|(n, _)| (g, n)))
            .collect();
    }

    /// A storage expression `v.f.g` as its variable and field path.
    fn storage_key(&self, mut n: NodeId) -> Option<(VarDefId, Vec<i32>)> {
        let mut path = Vec::new();
        loop {
            match self.ast.nodes[n].kind {
                NodeKind::Ident { .. } => {
                    path.reverse();
                    return self.ast.nodes[n].vdef.map(|v| (v, path));
                }
                NodeKind::Dot { obj, .. } if self.ast.nodes[n].field_idx >= 0 => {
                    path.push(self.ast.nodes[n].field_idx);
                    n = obj;
                }
                _ => return None,
            }
        }
    }
}
