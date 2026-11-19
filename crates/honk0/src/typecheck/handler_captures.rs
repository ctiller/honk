//! A handler copy changes operations, not the source function's captures.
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
}
