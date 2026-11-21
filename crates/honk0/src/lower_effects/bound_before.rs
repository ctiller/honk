//! Whether a name is a local where it is used (language §11.1), for the
//! effect lowering (rows.rs, lower.rs).

use std::collections::HashMap;

use crate::ast::*;

/// The functions by name, indexed as they are added: those below `upto`
/// (each named once its copy is renamed, before the next lookup).
#[derive(Default)]
pub struct FnNames {
    by_name: HashMap<String, Vec<FnId>>,
    upto: usize,
}

impl FnNames {
    /// The functions named `name`, in order.
    pub fn named(&mut self, ast: &Ast, name: &str) -> &[FnId] {
        for f in self.upto..ast.functions.len() {
            let n = ast.functions[f].name.clone();
            self.by_name.entry(n).or_default().push(f);
        }
        self.upto = ast.functions.len();
        self.by_name.get(name).map_or(&[][..], Vec::as_slice)
    }
}

/// Whether `name` is bound in `locals` (those of `ctx`) before position
/// `at`, and no nested function of its name declared since hides it there
/// (language §11.1).
pub fn bound_before(
    ast: &Ast,
    ctx: Option<FnId>,
    locals: &super::rows::Locals,
    name: &str,
    at: crate::diag::Line,
) -> bool {
    bound_before_among(ast, ctx, locals, name, at, None)
}

/// bound_before, with `named` (when given) holding every function named
/// `name`: the nested functions that may hide the local are among them.
pub fn bound_before_among(
    ast: &Ast,
    ctx: Option<FnId>,
    locals: &super::rows::Locals,
    name: &str,
    at: crate::diag::Line,
    named: Option<&[FnId]>,
) -> bool {
    let Some(&l) = locals.get(name) else {
        return false;
    };
    let before = |a: crate::diag::Line, b: crate::diag::Line| {
        a.file_idx == b.file_idx && (a.line, a.col) < (b.line, b.col)
    };
    if !(l.line == 0 || l.file_idx != at.file_idx || before(l, at)) {
        return false;
    }
    let mut c = ctx;
    while let Some(g) = c {
        let hides = |f: &crate::ast::SFunction| {
            f.is_nested
                && f.outer == Some(g)
                && f.name == name
                && (l.line == 0 || before(l, f.line))
                && before(f.line, at)
        };
        let hidden = match named {
            Some(ids) => ids.iter().any(|&f| hides(&ast.functions[f])),
            None => ast.functions.iter().any(hides),
        };
        if hidden {
            return false;
        }
        c = super::rows::lexical_outer(ast, g);
    }
    true
}
