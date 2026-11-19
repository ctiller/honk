//! A handler copy changes operations, not the source function's captures,
//! and its source's written row still bounds what it reaches (effects §3.1).
use super::state::*;
use crate::ast::*;

impl TypeCheck<'_> {
    pub fn handler_capture_site(&self, sf: FnId) -> Option<usize> {
        let source = self.ast.functions[sf].handled_original?;
        if !self.ast.functions[source].is_nested {
            return None;
        }
        let mut env = self.frames.last().and_then(|f| f.lexspec);
        loop {
            if let Some(&d) = self.declsiteof.get(&(env, source)) {
                return Some(d);
            }
            let parent = env?;
            env = self.ast.fnspecs[parent].lex_parent;
        }
    }

    pub fn preserve_handler_captures(&self, original: usize, site: &mut DeclSite) {
        let original = &self.declsites[original];
        site.vars = original.vars.clone();
        site.local_types = original.local_types.clone();
        // Bound operations and specialized callees are generated at the
        // handler. Ordinary names still resolve where the source was declared.
        site.fns.retain(|o| {
            let f = &self.ast.functions[o.sf];
            (f.handled_original.is_some() || f.name.starts_with("__honk_op_"))
                && !original
                    .fns
                    .iter()
                    .any(|old| self.ast.functions[old.sf].name == f.name)
        });
        site.fns.extend_from_slice(&original.fns);
    }

    /// Whether the written rows an operation `op` crosses on its way out
    /// of the function here name its capability `effect<args>` (effects
    /// §3.1: a written row bounds its function). A row that names `effect`
    /// only at other arguments does not; one that does not name it at all
    /// is judged by name before typechecking.
    pub fn row_admits(&mut self, op: FnId, effect: &str, args: &[TypeId]) -> bool {
        let mut at = self.cur_real_frame().sf;
        while let Some(g) = at {
            let mut o = self.ast.functions[op].outer;
            while let Some(h) = o {
                if h == g {
                    return true;
                }
                o = self.ast.functions[h].outer;
            }
            let mut original = g;
            while let Some(f) = self.ast.functions[original].handled_original {
                original = f;
            }
            let named: Vec<Vec<TypeId>> = (self.ast.surface.written_rows.get(&original))
                .into_iter()
                .flatten()
                .filter(|(e, _)| e == effect)
                .map(|(_, a)| a.clone())
                .collect();
            if !named.is_empty() {
                let mut admitted = false;
                for row in named {
                    let row: Vec<TypeId> = row.into_iter().map(|t| self.subst(t)).collect();
                    admitted |= self.type_args_eq(&row, args);
                }
                if !admitted {
                    return false;
                }
            }
            at = self.ast.functions[g].outer;
        }
        true
    }

    /// An operation whose only installations around it are of
    /// instantiations the written row it crosses does not name (§3.1).
    pub fn unbounded_instantiation(
        &mut self,
        callee: NodeId,
        effect: &str,
        args: &[TypeId],
        qualified: bool,
    ) -> ! {
        let leaf = crate::ast::split_name(effect, "").0;
        let shown = format!(
            "{leaf}<{}>",
            args.iter()
                .map(|&t| self.type_str(t))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let written = match &self.ast.nodes[callee].kind {
            NodeKind::Ident { name, .. } => self
                .ast
                .surface
                .written_callee
                .get(&callee)
                .unwrap_or(name)
                .clone(),
            _ => String::new(),
        };
        let op = crate::ast::split_name(&written, "").0;
        let what = if qualified {
            format!("{shown}::{op}")
        } else {
            written.clone()
        };
        self.error(
            callee,
            format!("unhandled capability {shown} in call to {what} (effects §3.1)"),
        );
    }
}
