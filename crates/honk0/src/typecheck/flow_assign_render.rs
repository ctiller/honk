//! Stores a `format` overload makes while a literal renders (§3.7).

use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    /// When the store at `at` is made by a `format` overload a literal is
    /// rendering: where the literal starts, and the parameter stored through.
    pub fn rendering_store(
        &self,
        at: NodeId,
        vd: VarDefId,
    ) -> Option<(crate::diag::Line, String, String)> {
        let n = self.frames.len();
        if n < 2 {
            return None;
        }
        let sf = self.frames[n - 1].sf?;
        if self.ast.functions[sf].name.split("__with").next() != Some("format") {
            return None;
        }
        let part = self.state_of(n - 2).renderarg?;
        let pl = self.ast.nodes[part].line;
        let lit = self
            .ast
            .surface
            .fliteral_at
            .iter()
            .filter(|(k, v)| k.file_idx == pl.file_idx && k.line == pl.line && v.col <= pl.col)
            .map(|(_, v)| *v)
            .max_by_key(|v| v.col)?;
        // Stored into a variable of a caller, through the literal's
        // function's parameter: the store is that function's call.
        let mut lit = lit;
        let mut through: Option<(String, String)> = None;
        let mut fi = n - 2;
        while fi > 0
            && let Some(fsf) = self.frames[fi].sf
            && self.depth(Some(vd)) <= self.frames[fi].scopebase as i32
            && let Some(call) = self.frames[fi].call
        {
            lit = self.ast.nodes[call].line;
            if let NodeKind::Call { callee, .. } = &self.ast.nodes[call].kind {
                lit = self.ast.nodes[*callee].line;
            }
            // The parameter the call passes the variable to.
            let vname = &self.ast.vardefs[vd].name;
            let param = match (&self.ast.nodes[call].kind, self.frames[fi].spec) {
                (NodeKind::Call { args, .. }, Some(sp)) => args
                    .iter()
                    .position(|&a| {
                        let mut a = a;
                        while let NodeKind::Unary { expr, .. } = self.ast.nodes[a].kind {
                            a = expr;
                        }
                        matches!(&self.ast.nodes[a].kind, NodeKind::Ident { name, .. } if name == vname)
                    })
                    .and_then(|i| self.ast.fnspecs[sp].params.get(i).copied()),
                _ => None,
            };
            if let Some(p) = param {
                let fname = self.ast.functions[fsf].name.clone();
                let fname = fname.split("__with").next().unwrap_or(&fname).to_string();
                through = Some((fname, self.ast.vardefs[p].name.clone()));
            }
            fi -= 1;
        }
        // The assignment storing `at`, or `at` itself.
        let lhs = self.ast.nodes.iter().find_map(|n| match &n.kind {
            NodeKind::Assign { lhs, rhs, .. } if *rhs == at || *lhs == at => Some(*lhs),
            _ => None,
        });
        let lhs = match &self.ast.nodes[at].kind {
            NodeKind::Assign { lhs, .. } => *lhs,
            _ => lhs?,
        };
        let NodeKind::Ident { name, .. } = &self.ast.nodes[lhs].kind else {
            return None;
        };
        let (func, param) = through.unwrap_or(("format".into(), name.clone()));
        Some((lit, func, param))
    }
}
