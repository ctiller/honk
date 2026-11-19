//! Resolve a pool's capability member before diagnosing missing storage.

use crate::ast::*;
use crate::diag::Line;
use crate::token::ArrayKind;

use super::state::TypeCheck;

impl TypeCheck<'_> {
    pub fn check_pool_member_result(&mut self, name: &str, ns: &str, at: Line, index: bool) {
        let Some((cap, member)) = name.split_once('.') else {
            return;
        };
        let (leaf, scope, _) = split_name(cap, ns);
        let Some(&effect) = self.ast.find_ns(scope).and_then(|n| n.effect_map.get(leaf)) else {
            return;
        };
        let Some(result) = self.ast.effects[effect]
            .members
            .iter()
            .find(|m| m.name == member)
            .and_then(|m| (m.rets.len() == 1).then(|| m.rets[0]))
        else {
            return;
        };
        // A generic result is judged once its instance has bound its types.
        if self.has_generics(result) {
            return;
        }
        let result = self.subst(result);
        if let TypeKind::Ref { sub, .. } = self.ast.types[result].kind
            && matches!(
                self.ast.types[sub].kind,
                TypeKind::Array {
                    akind: ArrayKind::Grow,
                    ..
                }
            )
        {
            return;
        }
        let mut shown = String::new();
        crate::dump::dump_type(self.ast, result, &mut shown, usize::MAX);
        let requirement = if index {
            "the array of an index type must be a pool member of a capability returning a grow-only array (T[>..]&)"
        } else {
            "a relative reference's pool must be a pool member returning a grow-only array"
        };
        self.error_line(at, format!("{requirement}, and {name} returns {shown}"));
    }
}
