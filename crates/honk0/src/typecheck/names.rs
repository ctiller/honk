//! The local part of the one scoped name lookup (language §11.1): of a
//! variable and nested functions of one name, the innermost wins, and in
//! one block the later declaration; a nested function following a `let`
//! of its name in its block is in scope only from its declaration on.

use super::state::*;
use crate::ast::*;

impl<'a> TypeCheck<'a> {
    /// Whether the code being checked is the standard library's own, which
    /// sees its hidden declarations first (§11.1).
    pub fn std_here(&self) -> bool {
        self.frames
            .iter()
            .rev()
            .find_map(|f| f.spec)
            .is_some_and(|s| {
                self.ast
                    .std_at(self.ast.functions[self.ast.fnspecs[s].sf].line)
            })
    }

    /// The innermost nested function of `name` declared in the current
    /// frame and reached, with the index of its scope.
    pub fn frame_fn(&self, name: &str) -> Option<(usize, FnId)> {
        let top = self.frames.len() - 1;
        let &(si, _, sf) = self.nested_by_name.get(name)?.last()?;
        (si >= self.frames[top].scopebase).then_some((si, sf))
    }

    /// Whether a nested function of the current frame hides local `v` of
    /// its name: it is in a deeper scope, or later in the same one.
    pub fn frame_fn_hides(&self, v: VarDefId) -> bool {
        let Some((si, sf)) = self.frame_fn(&self.ast.vardefs[v].name) else {
            return false;
        };
        let (fd, vd) = (si as i32 + 1, self.ast.vardefs[v].depth);
        fd > vd || (fd == vd && later(self.ast.functions[sf].line, self.ast.vardefs[v].line))
    }

    /// Whether `stmts[i]`, a nested function, follows a `let`, `var` or
    /// `const` of its name in the block, and so is in scope only from its
    /// declaration on (§11.1).
    pub fn late_fn(&self, stmts: &[NodeId], i: usize) -> bool {
        let NodeKind::FnDecl(sf) = self.ast.nodes[stmts[i]].kind else {
            return false;
        };
        let name = &self.ast.functions[sf].name;
        stmts[..i].iter().any(|&s| {
            matches!(&self.ast.nodes[s].kind, NodeKind::VarDecl { names, .. }
                if names.iter().any(|n| n == name))
        })
    }

    /// Drops from a declaration site what an inner declaration of its name
    /// hides there: `n_cur` of its variables are the declaring frame's own,
    /// and `blk` gives each of its functions declared in that frame's
    /// blocks with that scope's depth; the rest are outer.
    pub fn shadow_site(&self, site: &mut DeclSite, n_cur: usize, blk: &[(OuterFn, i32)]) {
        let vardefs = &self.ast.vardefs;
        let fns = &self.ast.functions;
        let beats = |v: VarDefId, o: &OuterFn, d: i32| {
            let vd = vardefs[v].depth;
            d > vd || (d == vd && later(fns[o.sf].line, vardefs[v].line))
        };
        let mut keep_vars = Vec::new();
        for (i, &v) in site.vars.iter().enumerate() {
            let name = &vardefs[v].name;
            let hidden = blk
                .iter()
                .any(|(o, d)| fns[o.sf].name == *name && (i >= n_cur || beats(v, o, *d)));
            if !hidden {
                keep_vars.push(v);
            }
        }
        let cur = &site.vars[..n_cur];
        // Only a function sharing a name with one of the frame's own
        // variables can be hidden; a site lists thousands of functions.
        if cur.is_empty() {
            site.vars = keep_vars;
            return;
        }
        let cur_names: super::state::FxSet<&str> =
            cur.iter().map(|&v| vardefs[v].name.as_str()).collect();
        let few = cur.len() <= 8;
        site.fns.retain(|o| {
            let name = &fns[o.sf].name;
            let shared = if few {
                cur.iter().any(|&v| vardefs[v].name == *name)
            } else {
                cur_names.contains(name.as_str())
            };
            if !shared {
                return true;
            }
            match blk.iter().find(|(b, _)| b == o) {
                Some((_, d)) => !cur
                    .iter()
                    .any(|&v| vardefs[v].name == *name && !beats(v, o, *d)),
                None => !cur.iter().any(|&v| vardefs[v].name == *name),
            }
        });
        site.vars = keep_vars;
    }
}

impl<'a> TypeCheck<'a> {
    /// A qualifier is looked up as any name and must mean a namespace
    /// (§11.1): `a` in `a::x`, used at `at`, that a local variable, nested
    /// function or type parameter declares is an error. Its namespace-level
    /// meaning is checked before (`scopes::check_qualifiers`).
    pub fn local_qualifier(&mut self, name: &str, at: NodeId) {
        if let Some(msg) = self.local_qualifier_msg(name) {
            self.error(at, msg);
        }
    }

    /// The error `local_qualifier` reports for `name`, if any.
    fn local_qualifier_msg(&mut self, name: &str) -> Option<String> {
        if name.starts_with("::") {
            return None;
        }
        let q = name.split_once("::")?.0.to_string();
        let mut fb = None;
        let local = self
            .lookup_var(&q, "", None)
            .filter(|&v| !self.ast.vardefs[v].is_global);
        let what = if local.is_some_and(|v| self.block_type_hides_var(&q, v)) {
            "type"
        } else if local.is_some() {
            "variable"
        } else if !self.lookup_local_fns(&q, &mut None).is_empty() {
            "function"
        } else if self.lookup_type_param(&q, &mut fb).is_some()
            || fb.is_some()
            || self.block_type_named(&q)
        {
            "type"
        } else {
            return None;
        };
        Some(format!("{q} is a {what}, not a namespace"))
    }

    /// A visible local type, including declaration-order shadowing (§11.1).
    fn block_type_named(&self, q: &str) -> bool {
        self.frames
            .len()
            .checked_sub(1)
            .is_some_and(|frame| self.visible_local_types(frame).iter().any(|t| t.name == q))
    }

    pub(super) fn local_type_decl_name(&self, n: NodeId) -> Option<&str> {
        match self.ast.nodes[n].kind {
            NodeKind::StructDecl(i) => Some(&self.ast.structs[i].name),
            NodeKind::EnumDecl(i) => Some(&self.ast.enums[i].name),
            NodeKind::AliasDecl(i) => Some(&self.ast.aliases[i].name),
            _ => self.local_type_names.get(&n),
        }
        .map(String::as_str)
    }

    /// Whether a block's local type is the innermost meaning of this value
    /// name (§11.1).
    pub fn block_type_hides_var(&self, name: &str, v: VarDefId) -> bool {
        if name.contains("::") {
            return false;
        }
        let var_depth = self.ast.vardefs[v].depth;
        let declared_type = self.frames.last().and_then(|f| f.decl).is_some_and(|d| {
            self.declsites[d]
                .local_types
                .iter()
                .any(|t| t.name == name && var_depth <= t.depth)
        });
        if declared_type {
            return true;
        }
        let base = self.frames.last().map_or(0, |f| f.scopebase);
        self.blockpos
            .iter()
            .filter(|bp| bp.scopeidx >= base)
            .any(|bp| {
                let NodeKind::Block { stmts, .. } = &self.ast.nodes[bp.block].kind else {
                    return false;
                };
                let ty = stmts
                    .iter()
                    .enumerate()
                    .find_map(|(i, s)| (self.local_type_decl_name(*s) == Some(name)).then_some(i));
                let Some(type_idx) = ty else {
                    return false;
                };
                let type_depth = bp.scopeidx as i32 + 1;
                if self.ast.vardefs[v].depth > type_depth {
                    return false;
                }
                let delayed = stmts[..type_idx].iter().any(|s| {
                    matches!(&self.ast.nodes[*s].kind, NodeKind::VarDecl { names, .. }
                        if names.iter().any(|n| n == name))
                });
                if delayed && bp.idx < type_idx {
                    return false;
                }
                let later_value = stmts.iter().enumerate().any(|(i, s)| {
                    i > type_idx
                        && i <= bp.idx
                        && matches!(self.ast.nodes[*s].kind, NodeKind::VarDecl { .. })
                        && self.ast.nodes[*s].defs.contains(&v)
                });
                !later_value
            })
    }

    /// Records the name a block's type declaration `n` declares.
    pub fn note_local_type(&mut self, n: NodeId) {
        let name = match self.ast.nodes[n].kind {
            NodeKind::StructDecl(i) => self.ast.structs[i].name.clone(),
            NodeKind::EnumDecl(i) => self.ast.enums[i].name.clone(),
            NodeKind::AliasDecl(i) => self.ast.aliases[i].name.clone(),
            _ => return,
        };
        self.local_type_names.insert(n, name);
    }

    /// Using a value as a type is an error (§11.1): a type written unqualified
    /// in `tid` whose name a local variable in scope declares.
    pub fn value_names_in_type(&mut self, tid: TypeId) {
        let mut names = Vec::new();
        written_type_names(self.ast, tid, &mut names, 0);
        for (name, at) in names {
            if let Some(w) = crate::resolve::get_written_qualified(self.ast, at) {
                if let Some(msg) = self.local_qualifier_msg(&w) {
                    self.error_line(at, msg);
                }
                continue;
            }
            if let Some(v) = self.lookup_var(&name, "", None)
                && !self.ast.vardefs[v].is_global
            {
                self.error_line(at, format!("{name} is a variable, not a type"));
            }
        }
    }
}

/// The named types written in `tid`, with where each is written.
fn written_type_names(
    ast: &Ast,
    tid: TypeId,
    out: &mut Vec<(String, crate::diag::Line)>,
    d: usize,
) {
    let t = &ast.types[tid];
    if t.alias_use || d > 64 {
        return;
    }
    let mut sub = Vec::new();
    match &t.kind {
        TypeKind::Struct { st, args, .. } => {
            out.push((ast.structs[*st].name.clone(), t.line));
            sub.extend(args);
        }
        TypeKind::Enum { en, args, .. } => {
            out.push((ast.enums[*en].name.clone(), t.line));
            sub.extend(args);
        }
        TypeKind::Generic { name, args, .. } => {
            out.push((name.clone(), t.line));
            sub.extend(args);
        }
        TypeKind::Array { sub: s, .. }
        | TypeKind::Slice { sub: s }
        | TypeKind::Ref { sub: s, .. } => sub.push(*s),
        TypeKind::Fn { args, rets, .. } => {
            sub.extend(args);
            sub.extend(rets);
        }
        _ => {}
    }
    for s in sub {
        written_type_names(ast, s, out, d + 1);
    }
}

fn later(a: crate::diag::Line, b: crate::diag::Line) -> bool {
    (a.file_idx, a.line, a.col) > (b.file_idx, b.line, b.col)
}

impl DeclSite {
    /// Indexes `fns` by name (`by_name`).
    pub fn index_names(&mut self, functions: &[SFunction]) {
        // (The names gathered first: the sort then compares them in place
        // rather than through the functions table. A stable sort, as before.)
        let mut keyed: Vec<(&str, u32)> = self
            .fns
            .iter()
            .enumerate()
            .map(|(i, o)| (functions[o.sf].name.as_str(), i as u32))
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(b.0));
        self.by_name = keyed.into_iter().map(|(_, i)| i).collect();
    }

    /// The functions `fns` lists named `name`, in their order there.
    pub fn named<'s>(
        &'s self,
        functions: &'s [SFunction],
        name: &'s str,
    ) -> impl Iterator<Item = OuterFn> + 's {
        let key = |i: &u32| functions[self.fns[*i as usize].sf].name.as_str();
        let lo = self.by_name.partition_point(|i| key(i) < name);
        let hi = lo + self.by_name[lo..].partition_point(|i| key(i) == name);
        self.by_name[lo..hi].iter().map(|&i| self.fns[i as usize])
    }

    /// The functions site d lists named `name`, in their order there: its
    /// own, then its parent's unless it drops the name.
    pub fn named_in(
        sites: &[DeclSite],
        d: usize,
        functions: &[SFunction],
        name: &str,
    ) -> Vec<OuterFn> {
        let mut out = Vec::new();
        let mut cur = Some(d);
        while let Some(i) = cur {
            let s = &sites[i];
            out.extend(s.named(functions, name));
            if s.drop.iter().any(|n| n == name) {
                break;
            }
            cur = s.parent;
        }
        out
    }

    /// Every function site d lists, in order (its own, then its parent's
    /// not dropped).
    pub fn all_fns(sites: &[DeclSite], d: usize, functions: &[SFunction]) -> Vec<OuterFn> {
        let s = &sites[d];
        let mut out = s.fns.clone();
        if let Some(p) = s.parent {
            let rest = Self::all_fns(sites, p, functions);
            out.extend(
                rest.into_iter()
                    .filter(|o| !s.drop.iter().any(|n| *n == functions[o.sf].name)),
            );
        }
        out
    }
}
