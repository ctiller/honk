//! Reference contents at the current execution point, rather than store history.
use super::resource_places::overlaps;
use crate::ast::*;
use crate::token::TType;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Targets {
    pub places: HashSet<FieldPath>,
    pub unknown: bool,
}
impl Targets {
    pub fn join(&mut self, other: &Self) {
        self.places.extend(other.places.iter().cloned());
        self.unknown |= other.unknown;
    }
    fn one(place: FieldPath) -> Self {
        Self {
            places: HashSet::from([place]),
            unknown: false,
        }
    }
}
pub(super) type Value = HashMap<Vec<usize>, Targets>;
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Slots {
    pub refs: HashMap<FieldPath, Targets>,
    pub known: HashSet<VarDefId>,
    pub values: HashMap<NodeId, Value>,
    pub result: Value,
}
fn merge_value(a: &mut Value, b: &Value) {
    for (p, t) in b {
        a.entry(p.clone()).or_default().join(t);
    }
}
pub(super) fn shape(ast: &Ast, t: TypeId) -> Value {
    fn visit(ast: &Ast, t: TypeId, p: Vec<usize>, seen: &mut HashSet<TypeId>, out: &mut Value) {
        if !seen.insert(t) {
            return;
        }
        match &ast.types[t].kind {
            TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } => {
                let mut nested = Value::new();
                if !super::resources::is_linear(ast, *sub) {
                    visit(ast, *sub, Vec::new(), seen, &mut nested);
                }
                if super::resources::is_linear(ast, *sub) || !nested.is_empty() {
                    out.insert(
                        p,
                        Targets {
                            unknown: true,
                            ..Targets::default()
                        },
                    );
                }
            }
            TypeKind::Struct { inst: Some(i), .. } => {
                for (idx, t) in ast.structinsts[*i].ftypes.iter().enumerate() {
                    if let Some(t) = t {
                        let mut p = p.clone();
                        p.push(idx);
                        visit(ast, *t, p, seen, out);
                    }
                }
            }
            TypeKind::Array { sub, .. } => visit(ast, *sub, p, seen, out),
            TypeKind::Variant { adt, .. } => visit(ast, *adt, p, seen, out),
            TypeKind::Enum { inst: Some(i), .. } => {
                for fields in &ast.enuminsts[*i].vftypes {
                    for t in fields.iter().flatten() {
                        visit(ast, *t, p.clone(), seen, out);
                    }
                }
            }
            _ => {}
        }
        seen.remove(&t);
    }
    let mut out = Value::new();
    visit(ast, t, Vec::new(), &mut HashSet::new(), &mut out);
    out
}
impl Slots {
    pub fn join(&mut self, b: &Self) {
        for (p, t) in &b.refs {
            self.refs.entry(p.clone()).or_default().join(t);
        }
        // A missing fact on a reaching path cannot establish a precise target.
        for (p, t) in &mut self.refs {
            if !b.refs.contains_key(p) {
                t.unknown = true;
            }
        }
        self.known.extend(&b.known);
        for (n, v) in &b.values {
            merge_value(self.values.entry(*n).or_default(), v);
        }
        merge_value(&mut self.result, &b.result);
    }
    pub fn value(&self, n: NodeId) -> Value {
        self.values.get(&n).cloned().unwrap_or_default()
    }
    fn read(&self, places: &Targets, ty: Option<TypeId>, ast: &Ast) -> Value {
        let mut out = Value::new();
        for (p, t) in &self.refs {
            for base in &places.places {
                if p.0 == base.0 && p.1.starts_with(&base.1) {
                    out.entry(p.1[base.1.len()..].to_vec()).or_default().join(t);
                }
            }
        }
        if places.unknown
            && let Some(t) = ty
        {
            merge_value(&mut out, &shape(ast, t));
        }
        out
    }
    fn projected_base(&self, ast: &Ast, obj: NodeId) -> Targets {
        let base = self.address(ast, obj);
        if ast.nodes[obj]
            .expr_type
            .is_some_and(|t| ast.types[t].is_ref_or_slice())
        {
            self.read(&base, ast.nodes[obj].expr_type, ast)
                .get(&Vec::new())
                .cloned()
                .unwrap_or(Targets {
                    unknown: true,
                    ..Targets::default()
                })
        } else {
            base
        }
    }
    pub fn address(&self, ast: &Ast, n: NodeId) -> Targets {
        match ast.nodes[n].kind {
            NodeKind::Ident { .. } => ast.nodes[n]
                .vdef
                .map(|v| Targets::one((v, Vec::new())))
                .unwrap_or_default(),
            NodeKind::Dot { obj, .. } => {
                let mut base = self.projected_base(ast, obj);
                if let Ok(i) = usize::try_from(ast.nodes[n].field_idx) {
                    base.places = base
                        .places
                        .into_iter()
                        .map(|(v, mut p)| {
                            p.push(i);
                            (v, p)
                        })
                        .collect();
                } else {
                    base.unknown = true;
                }
                base
            }
            NodeKind::Index { obj, idx } => {
                let mut base = self.projected_base(ast, obj);
                if let NodeKind::IntLit { val, .. } = ast.nodes[idx].kind {
                    if let Ok(i) = usize::try_from(val) {
                        base.places = base
                            .places
                            .into_iter()
                            .map(|(v, mut p)| {
                                p.push(i);
                                (v, p)
                            })
                            .collect();
                    } else {
                        base.unknown = true;
                    }
                } else {
                    base.unknown = true;
                }
                base
            }
            _ => Targets {
                unknown: true,
                ..Targets::default()
            },
        }
    }
    pub fn converted(&self, ast: &Ast, n: NodeId, dest: Option<TypeId>) -> Value {
        let value = self.value(n);
        if dest.is_some_and(|t| ast.types[t].is_ref_or_slice()) {
            if ast.nodes[n]
                .expr_type
                .is_some_and(|t| ast.types[t].is_ref_or_slice())
                && value.contains_key(&Vec::new())
            {
                value
            } else {
                HashMap::from([(Vec::new(), self.address(ast, n))])
            }
        } else {
            value
        }
    }
    pub fn store(&mut self, at: &Targets, value: &Value) {
        let exact = !at.unknown && at.places.len() == 1;
        if at.unknown {
            for t in self.refs.values_mut() {
                t.unknown = true;
            }
        }
        for base in &at.places {
            self.known.insert(base.0);
            if exact {
                self.refs
                    .retain(|p, _| p.0 != base.0 || !p.1.starts_with(&base.1));
            }
            for (p, t) in value {
                let mut path = base.1.clone();
                path.extend(p);
                let key = (base.0, path);
                if exact {
                    self.refs.insert(key, t.clone());
                } else {
                    self.refs.entry(key).or_default().join(t);
                }
            }
        }
    }
    pub fn bind_unknown(&mut self, ast: &Ast, v: VarDefId) {
        let value = ast.vardefs[v].ty.map(|t| shape(ast, t)).unwrap_or_default();
        self.store(&Targets::one((v, Vec::new())), &value);
    }
    /// `v` takes `n`'s reference slots, including a reference to a scalar
    /// inside a tracked value (`let r = &t.value;`, `View { r: t.value }`),
    /// which follows or blocks that value's move (language §9.8).
    pub fn bind(&mut self, ast: &Ast, v: VarDefId, n: NodeId) {
        let value = self.converted(ast, n, ast.vardefs[v].ty);
        self.store(&Targets::one((v, Vec::new())), &value);
    }
    pub fn finish(&mut self, ast: &Ast, n: NodeId) {
        let node = &ast.nodes[n];
        let value = match &node.kind {
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. } => {
                self.read(&self.address(ast, n), node.expr_type, ast)
            }
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => {
                if ast.nodes[*expr]
                    .expr_type
                    .is_some_and(|t| ast.types[t].is_ref_or_slice())
                {
                    self.value(*expr)
                } else {
                    HashMap::from([(Vec::new(), self.address(ast, *expr))])
                }
            }
            NodeKind::StructLit { inits, .. } => {
                let mut out = Value::new();
                for (i, f) in inits.iter().enumerate() {
                    let Some(&idx) = node.field_indices.get(i) else {
                        continue;
                    };
                    let ty = node.sinst.and_then(|s| ast.structinsts[s].ftypes[idx]);
                    for (p, t) in self.converted(ast, f.val, ty) {
                        let mut path = vec![idx];
                        path.extend(p);
                        out.insert(path, t);
                    }
                }
                out
            }
            NodeKind::ArrayLit {
                elems, fill_val, ..
            } => {
                let sub = node.expr_type.and_then(|t| match ast.types[t].kind {
                    TypeKind::Array { sub, .. } => Some(sub),
                    _ => None,
                });
                let mut out = Value::new();
                for (i, &child) in elems.iter().enumerate() {
                    for (p, t) in self.converted(ast, child, sub) {
                        let mut path = vec![i];
                        path.extend(p);
                        out.insert(path, t);
                    }
                }
                if fill_val.is_some()
                    && let Some(t) = node.expr_type
                {
                    merge_value(&mut out, &shape(ast, t));
                }
                out
            }
            NodeKind::MatchExpr { arms, .. } => {
                let mut out = Value::new();
                for arm in arms {
                    if let Some(b) = arm.body {
                        merge_value(&mut out, &self.value(b));
                    }
                }
                out
            }
            NodeKind::Block { tail: Some(t), .. }
            | NodeKind::EarlyBlock(t)
            | NodeKind::InlineBlock { body: t, .. } => self.value(*t),
            NodeKind::IfExpr { then_b, else_b, .. } => {
                let mut v = self.value(*then_b);
                if let Some(b) = else_b {
                    merge_value(&mut v, &self.value(*b));
                }
                v
            }
            NodeKind::Call { .. } => self.value(n),
            _ => node.expr_type.map(|t| shape(ast, t)).unwrap_or_default(),
        };
        if value.is_empty() {
            self.values.remove(&n);
        } else {
            self.values.insert(n, value);
        }
    }
    fn reaches(&self, t: &Targets, target: &FieldPath, seen: &mut HashSet<FieldPath>) -> bool {
        t.unknown
            || t.places.iter().any(|p| {
                overlaps(p, target)
                    || (seen.insert(p.clone())
                        && self
                            .refs
                            .iter()
                            .any(|(q, t)| overlaps(p, q) && self.reaches(t, target, seen)))
            })
    }
    /// Every reference to `src` or a place inside it targets the same place
    /// in `dst` instead.
    pub fn retarget(&mut self, src: VarDefId, dst: &FieldPath) {
        for t in self.refs.values_mut() {
            t.places = t
                .places
                .drain()
                .map(|(v, p)| {
                    if v == src {
                        let mut moved = dst.clone();
                        moved.1.extend(p);
                        moved
                    } else {
                        (v, p)
                    }
                })
                .collect();
        }
    }
    pub fn borrowed(&self, owner: VarDefId, live: &HashSet<FieldPath>) -> bool {
        self.borrowed_place(&(owner, Vec::new()), live)
    }
    pub fn borrowed_place(&self, target: &FieldPath, live: &HashSet<FieldPath>) -> bool {
        self.refs.iter().any(|(p, t)| {
            live.iter().any(|q| {
                if !overlaps(p, q) {
                    return false;
                }
                let suffix = if q.1.starts_with(&p.1) {
                    &q.1[p.1.len()..]
                } else {
                    &[]
                };
                let address = suffix.last() == Some(&usize::MAX);
                let suffix = if address {
                    &suffix[..suffix.len() - 1]
                } else {
                    suffix
                };
                let mut projected = t.clone();
                if !suffix.is_empty() {
                    projected.places = projected
                        .places
                        .into_iter()
                        .map(|(v, mut p)| {
                            p.extend(suffix);
                            (v, p)
                        })
                        .collect();
                }
                if address {
                    if !suffix.is_empty() {
                        let mut resolved = Targets::default();
                        for p in &projected.places {
                            if let Some(t) = self.refs.get(p) {
                                resolved.join(t);
                            }
                        }
                        resolved.unknown |= projected.unknown;
                        projected = resolved;
                    }
                    projected.unknown || projected.places.iter().any(|p| overlaps(p, target))
                } else {
                    self.reaches(&projected, target, &mut HashSet::new())
                }
            })
        })
    }
    pub fn loans(&self, v: &Value, owner: VarDefId) -> bool {
        v.values()
            .any(|t| self.reaches(t, &(owner, Vec::new()), &mut HashSet::new()))
    }
}
