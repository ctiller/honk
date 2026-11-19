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

    /// `__iK_m` names instance K's member `m`; one returning a resizable
    /// array that is not grow-only is no pool (§3.9, §5.2).
    pub fn instance_member_not_pool(&mut self, pool_name: &str, line: crate::diag::Line) {
        let Some((k, m)) = pool_name
            .strip_prefix("__i")
            .and_then(|r| r.split_once('_'))
            .filter(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
        else {
            return;
        };
        let suffix = format!("__i{k}");
        let sub = self.ast.effects.iter().find_map(|e| {
            if !e.name.ends_with(&suffix) {
                return None;
            }
            let d = e.members.iter().find(|d| d.name == m && !d.is_effect)?;
            let &rt = d.rets.first()?;
            match self.ast.types[rt].kind {
                TypeKind::Ref { sub, .. } => Some(sub),
                _ => None,
            }
        });
        let Some(sub) = sub else {
            return;
        };
        if !matches!(self.ast.types[sub].kind, TypeKind::Array { akind, .. } if akind != ArrayKind::Grow)
        {
            return;
        }
        let ts = self.type_str(sub);
        let msg = self.declared_generically(format!(
            "in {pool_name}: a relative reference's pool must be a grow-only resizable pool member ({pool_name}: T[>..]), not {ts} (§3.9)"
        ));
        self.error_line(line, msg);
    }
}
