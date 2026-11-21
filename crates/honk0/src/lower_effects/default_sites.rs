//! Parameter defaults' effects (language §7.1): a call omitting an argument
//! evaluates its default, so the default's effects are the call's.

use super::rows::SiteWalk;
use crate::ast::*;

impl SiteWalk<'_, '_> {
    /// The effects of the defaults a call leaves out (the first `given`
    /// parameters are passed) are the call's, not its callee's (language
    /// §7.1): sites at the call.
    pub(super) fn default_sites(
        &mut self,
        n: NodeId,
        fns: &[FnId],
        given: usize,
        handled: &[String],
        what: &str,
    ) {
        let ast = self.ast;
        for &f in fns {
            for (i, p) in ast.functions[f].params.iter().enumerate().skip(given) {
                let Some(d) = p.default_val else { continue };
                if self.in_defaults.contains(&(f, i)) {
                    continue;
                }
                let mut w = SiteWalk::new(self.rows, ast, Some(f));
                w.in_defaults = self.in_defaults.clone();
                w.in_defaults.push((f, i));
                w.walk(d, &mut handled.to_vec());
                for s in w.sites {
                    self.site(n, &s.handled, s.kind, what);
                }
            }
        }
    }
}
