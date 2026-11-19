//! Local integer constants use the values checked at their declarations, not
//! initializer names re-resolved in the scope of a later constant use.
use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    /// Capture a declaration's integer value without making typed identifier
    /// reads adaptable. The expression has already been checked and fitted.
    pub fn integer_initializer_value(
        &mut self,
        init: NodeId,
        checked: &Val,
        ann: Option<TypeId>,
    ) -> Option<Val> {
        let mut value = checked.clone();
        if value.ck != ConstKind::Int && !value.notconst {
            if !matches!(self.ast.nodes[init].kind, NodeKind::Ident { .. }) {
                return None;
            }
            let d = self.ast.nodes[init].vdef?;
            let mut literal = false;
            value = Val::default();
            if !self.local_integer_value(d, init, &mut value, &mut literal, None) {
                return None;
            }
            value.constfrom = Some(d);
        }
        let ty = ann.or(value.ty)?;
        let TypeKind::PrimInt(storage) = self.ast.types[ty].kind else {
            return None;
        };
        if ann.is_some() && value.notconst {
            value.ival = wrap_storage(!value.litlo, storage);
            value.uns = storage == crate::token::IntStorage::U64 && value.ival < 0;
            value.notconst = false;
            value.ck = ConstKind::Int;
        }
        Some(value)
    }

    pub fn local_integer_constant(&self, d: VarDefId) -> bool {
        let vd = &self.ast.vardefs[d];
        !vd.is_var
            && !vd.is_param
            && vd.ref_write.is_none()
            && (vd.const_int || vd.const_lit)
            && vd.ty.is_some_and(|t| is_int_t(&self.ast.types[t]))
    }

    pub fn local_integer_value(
        &mut self,
        d: VarDefId,
        at: NodeId,
        v: &mut Val,
        literal: &mut bool,
        use_ctx: Option<&mut ConstUse>,
    ) -> bool {
        if !self.local_integer_constant(d) {
            return false;
        }
        self.require_assigned(d, at);
        let vd = &self.ast.vardefs[d];
        let (ty, adapts, not, val, uns) = (
            vd.ty.unwrap(),
            vd.const_lit,
            vd.const_not,
            vd.const_val,
            vd.const_uns,
        );
        v.ty = Some(self.ast.plain_of(ty));
        v.ck = ConstKind::Int;
        v.ival = val;
        v.uns = uns;
        v.notconst = not;
        if not {
            v.ck = ConstKind::None;
            v.flexint = true;
            v.litlo = !val;
            v.lithi = !val;
        }
        *literal = adapts;
        if let Some(ctx) = use_ctx {
            if ctx.named.is_none() {
                ctx.named = Some(d);
            }
            let mut cur = Some(d);
            while let Some(def) = cur {
                self.rely_on_constant(ctx, def);
                cur = self.ast.vardefs[def].const_from;
            }
        }
        true
    }
}
