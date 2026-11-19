//! A handler copy changes operations, not the source function's captures.
use super::state::*;
use crate::ast::*;

impl TypeCheck<'_> {
    pub fn preserve_handler_captures(&self, sf: FnId, site: &mut DeclSite) {
        let Some(source) = self.ast.functions[sf].handled_original else {
            return;
        };
        if !self.ast.functions[source].is_nested {
            return;
        }
        let mut env = self.frames.last().and_then(|f| f.lexspec);
        let original = loop {
            if let Some(&d) = self.declsiteof.get(&(env, source)) {
                break &self.declsites[d];
            }
            let Some(parent) = env else {
                return;
            };
            env = self.ast.fnspecs[parent].lex_parent;
        };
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
}
