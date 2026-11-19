//! Destructuring (language §4.4, §6.4, §6.5, §14.1): a pattern in a
//! declaration, a `for` binder, an `if let` / `guard let`, or an
//! assignment, rewritten as declarations and assignments of each binder
//! from a path into the destructured value. A variant pattern of `if let`
//! and `guard let` matches the value first.

use crate::ast::*;
use crate::diag::Line;
use crate::parser::Parser;
use crate::token::TType;

/// A destructuring pattern.
#[derive(Debug, Clone)]
pub enum DPat {
    /// A binder.
    Bind(String, Line),
    /// `Name { f, g: p, .. }`, `Enum.Variant { … }`.
    Adt {
        variant: Option<String>,
        fields: Vec<(String, DPat)>,
        at: Line,
    },
    /// `[p, q, ..rest]`.
    Array(Vec<DElem>, Line),
}

#[derive(Debug, Clone)]
pub enum DElem {
    Pat(DPat),
    /// `..` or `..name`.
    Rest(Option<(String, Line)>),
}

/// One step of the path from the destructured value to a binder.
#[derive(Debug, Clone)]
enum Step {
    Field(String),
    Index(i64),
    /// The element `n` from the end.
    FromEnd(i64),
    /// The elements from `lo` up to `n` from the end.
    Rest(i64, i64),
}

impl<'a, 'b> Parser<'a, 'b> {
    /// Whether a destructuring pattern starts here, where a binder name
    /// could too.
    pub fn starts_destructure(&self) -> bool {
        match self.lex.token {
            TType::LBracket => true,
            TType::ColonColon => true,
            TType::Ident => matches!(
                self.lex.next,
                TType::LCurly | TType::Dot | TType::ColonColon | TType::Lt
            ),
            _ => false,
        }
    }

    pub fn parse_destructure(&mut self) -> DPat {
        let at = self.loc();
        if self.lex.token == TType::LBracket {
            self.advance();
            let mut elems = Vec::new();
            while self.lex.token != TType::RBracket && self.lex.token != TType::Eof {
                if self.lex.token == TType::DotDot {
                    self.advance();
                    let name = if self.lex.token == TType::Ident {
                        let l = self.loc();
                        Some((self.expect_ident_context("array pattern"), l))
                    } else {
                        None
                    };
                    if elems.iter().any(|e| matches!(e, DElem::Rest(_))) {
                        self.fail("an array pattern takes one `..`");
                    }
                    elems.push(DElem::Rest(name));
                } else {
                    elems.push(DElem::Pat(
                        self.parse_binder_or_destructure("array pattern"),
                    ));
                }
                if self.lex.token != TType::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_context(TType::RBracket, "array pattern");
            return DPat::Array(elems, at);
        }
        let _ = self.parse_qualified_name();
        let _ = self.parse_tyargs();
        let variant = if self.lex.token == TType::Dot {
            self.advance();
            Some(self.expect_ident_context("variant pattern"))
        } else {
            None
        };
        self.expect_context(TType::LCurly, "destructuring pattern");
        let mut fields = Vec::new();
        while self.lex.token != TType::RCurly && self.lex.token != TType::Eof {
            if self.lex.token == TType::DotDot {
                self.advance();
                if self.lex.token == TType::Comma {
                    self.advance();
                }
                break;
            }
            let fat = self.loc();
            let fname = self.expect_ident_context("field pattern");
            let p = if self.lex.token == TType::Colon {
                self.advance();
                self.parse_binder_or_destructure("field pattern")
            } else {
                DPat::Bind(fname.clone(), fat)
            };
            fields.push((fname, p));
            if self.lex.token != TType::Comma {
                break;
            }
            self.advance();
        }
        self.expect_context(TType::RCurly, "destructuring pattern");
        DPat::Adt {
            variant,
            fields,
            at,
        }
    }

    fn parse_binder_or_destructure(&mut self, what: &str) -> DPat {
        if self.starts_destructure() {
            return self.parse_destructure();
        }
        let l = self.loc();
        DPat::Bind(self.expect_ident_context(what), l)
    }

    fn temp_name(&mut self) -> String {
        self.destructure_temps += 1;
        format!("__destructured{}", self.destructure_temps)
    }

    fn ident_node(&mut self, name: &str, at: Line) -> NodeId {
        let id = self.ast.new_node(
            NodeKind::Ident {
                name: name.to_string(),
                ns: self.current_ns.clone(),
            },
            at,
        );
        self.ast.finish(id, at)
    }

    fn int_node(&mut self, v: i64, at: Line) -> NodeId {
        let id = self.ast.new_node(
            NodeKind::IntLit {
                val: v,
                attr: String::new(),
                is_uns: false,
            },
            at,
        );
        self.ast.finish(id, at)
    }

    fn path_node(&mut self, root: &str, steps: &[Step], at: Line) -> NodeId {
        let mut n = self.ident_node(root, at);
        for s in steps {
            let kind = match s {
                Step::Field(f) => NodeKind::Dot {
                    obj: n,
                    name: f.clone(),
                    ns: String::new(),
                    incomplete: false,
                },
                Step::Index(i) => NodeKind::Index {
                    obj: n,
                    idx: self.int_node(*i, at),
                },
                Step::FromEnd(j) => {
                    let whole = self.clone_path(n, at);
                    let len = self.ast.new_node(
                        NodeKind::Dot {
                            obj: whole,
                            name: "len".to_string(),
                            ns: String::new(),
                            incomplete: false,
                        },
                        at,
                    );
                    let len = self.ast.finish(len, at);
                    let jn = self.int_node(*j, at);
                    let idx = self.ast.new_node(
                        NodeKind::Binary {
                            op: TType::Minus,
                            lhs: len,
                            rhs: jn,
                        },
                        at,
                    );
                    let idx = self.ast.finish(idx, at);
                    NodeKind::Index { obj: n, idx }
                }
                Step::Rest(lo, j) => NodeKind::SliceExpr {
                    obj: n,
                    lo: Some(self.int_node(*lo, at)),
                    hi: Some(self.int_node(*j, at)),
                    lo_from_end: false,
                    hi_from_end: true,
                },
            };
            n = self.ast.new_node(kind, at);
            n = self.ast.finish(n, at);
        }
        n
    }

    /// A fresh copy of path expression `n` (identifiers, fields, indices).
    fn clone_path(&mut self, n: NodeId, at: Line) -> NodeId {
        let kind = match self.ast.nodes[n].kind.clone() {
            NodeKind::Dot {
                obj,
                name,
                ns,
                incomplete,
            } => NodeKind::Dot {
                obj: self.clone_path(obj, at),
                name,
                ns,
                incomplete,
            },
            NodeKind::Index { obj, idx } => NodeKind::Index {
                obj: self.clone_path(obj, at),
                idx: self.clone_path(idx, at),
            },
            NodeKind::Binary { op, lhs, rhs } => NodeKind::Binary {
                op,
                lhs: self.clone_path(lhs, at),
                rhs: self.clone_path(rhs, at),
            },
            NodeKind::SliceExpr {
                obj,
                lo,
                hi,
                lo_from_end,
                hi_from_end,
            } => NodeKind::SliceExpr {
                obj: self.clone_path(obj, at),
                lo: lo.map(|x| self.clone_path(x, at)),
                hi: hi.map(|x| self.clone_path(x, at)),
                lo_from_end,
                hi_from_end,
            },
            k => k,
        };
        let id = self.ast.new_node(kind, at);
        self.ast.finish(id, at)
    }

    /// Each binder of `p` with its path from the value.
    fn pattern_binders(p: &DPat, steps: &mut Vec<Step>, out: &mut Vec<(String, Line, Vec<Step>)>) {
        match p {
            DPat::Bind(name, at) => out.push((name.clone(), *at, steps.clone())),
            DPat::Adt { fields, .. } => {
                for (f, sub) in fields {
                    steps.push(Step::Field(f.clone()));
                    Self::pattern_binders(sub, steps, out);
                    steps.pop();
                }
            }
            DPat::Array(elems, _) => {
                let rest = elems.iter().position(|e| matches!(e, DElem::Rest(_)));
                let after = rest.map_or(0, |r| (elems.len() - r - 1) as i64);
                for (i, e) in elems.iter().enumerate() {
                    let step = match rest {
                        Some(r) if i > r => Step::FromEnd(elems.len() as i64 - i as i64),
                        Some(r) if i == r => Step::Rest(r as i64, after),
                        _ => Step::Index(i as i64),
                    };
                    match e {
                        DElem::Pat(sub) => {
                            steps.push(step);
                            Self::pattern_binders(sub, steps, out);
                            steps.pop();
                        }
                        DElem::Rest(Some((name, at))) => {
                            steps.push(step);
                            out.push((name.clone(), *at, steps.clone()));
                            steps.pop();
                        }
                        DElem::Rest(None) => {}
                    }
                }
            }
        }
    }

    fn binders_of(p: &DPat) -> Vec<(String, Line, Vec<Step>)> {
        let mut out = Vec::new();
        Self::pattern_binders(p, &mut Vec::new(), &mut out);
        out
    }

    pub fn local_decl(&mut self, is_var: bool, name: &str, init: NodeId, at: Line) -> NodeId {
        let vd = self.ast.new_node(
            NodeKind::VarDecl {
                is_var,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![name.to_string()],
                ns: self.current_ns.clone(),
                ty: None,
                inits: vec![init],
                doc: String::new(),
            },
            at,
        );
        self.ast.surface.decl_names_at.insert(vd, vec![at]);
        self.ast.finish(vd, self.prev_loc())
    }

    /// The declarations of `p`'s binders from `root`.
    fn binder_decls(&mut self, p: &DPat, root: &str, is_var: bool) -> Vec<NodeId> {
        let mut out = Vec::new();
        for (name, at, steps) in Self::binders_of(p) {
            let path = self.path_node(root, &steps, at);
            out.push(self.local_decl(is_var, &name, path, at));
        }
        out
    }

    /// `let p = init;`: the declarations, the value's own first when it is
    /// not a name.
    pub fn destructure_decl(
        &mut self,
        p: &DPat,
        init: NodeId,
        is_var: bool,
        line: Line,
    ) -> Vec<NodeId> {
        let mut out = Vec::new();
        let root = match &self.ast.nodes[init].kind {
            NodeKind::Ident { name, ns } if ns == &self.current_ns && !name.contains("::") => {
                name.clone()
            }
            _ => {
                let t = self.temp_name();
                out.push(self.local_decl(false, &t, init, line));
                t
            }
        };
        out.extend(self.binder_decls(p, &root, is_var));
        out
    }

    /// `p = rhs;`: the value first, then each binder assigned (a block).
    pub fn destructure_assign(&mut self, p: &DPat, rhs: NodeId, line: Line) -> NodeId {
        let t = self.temp_name();
        let mut stmts = vec![self.local_decl(false, &t, rhs, line)];
        for (name, at, steps) in Self::binders_of(p) {
            let path = self.path_node(&t, &steps, at);
            let lhs = self.ident_node(&name, at);
            let a = self.ast.new_node(
                NodeKind::Assign {
                    op: TType::Assign,
                    lhs,
                    rhs: path,
                },
                at,
            );
            stmts.push(self.ast.finish(a, self.prev_loc()));
        }
        let b = self.ast.new_node(
            NodeKind::Block {
                stmts,
                tail: None,
                broken_at: -1,
            },
            line,
        );
        self.ast.finish(b, self.prev_loc())
    }

    /// The pattern an assignment's left side spells as an expression
    /// (`[a, b]`, `Point { x, y: q, .. }`), if it is one.
    pub fn expr_pattern(&mut self, e: NodeId) -> Option<DPat> {
        let at = self.ast.nodes[e].line;
        match self.ast.nodes[e].kind.clone() {
            NodeKind::ArrayLit {
                elems,
                fill_val: None,
                fill_count: None,
                cap_expr: None,
            } => {
                let mut out = Vec::new();
                for x in elems {
                    out.push(DElem::Pat(self.expr_binder(x)?));
                }
                Some(DPat::Array(out, at))
            }
            NodeKind::StructLit { inits, .. } => {
                let mut fields = Vec::new();
                for fi in inits {
                    // `Point { x, y }` parses as positional: each name is
                    // its field's binder.
                    let name = if fi.name.is_empty() {
                        match &self.ast.nodes[fi.val].kind {
                            NodeKind::Ident { name, .. } => name.clone(),
                            _ => return None,
                        }
                    } else {
                        fi.name.clone()
                    };
                    fields.push((name, self.expr_binder(fi.val)?));
                }
                Some(DPat::Adt {
                    variant: None,
                    fields,
                    at,
                })
            }
            _ => None,
        }
    }

    fn expr_binder(&mut self, x: NodeId) -> Option<DPat> {
        match &self.ast.nodes[x].kind {
            NodeKind::Ident { name, .. } => Some(DPat::Bind(name.clone(), self.ast.nodes[x].line)),
            _ => self.expr_pattern(x),
        }
    }

    /// `if let p = e then_b else else_b`: a variant pattern matches `e`
    /// first (§6.4); a struct or array pattern always binds.
    pub fn if_let(
        &mut self,
        p: &DPat,
        e: NodeId,
        then_b: NodeId,
        else_b: Option<NodeId>,
        line: Line,
    ) -> NodeId {
        let variant = match p {
            DPat::Adt {
                variant: Some(v), ..
            } => Some(v.clone()),
            _ => None,
        };
        let Some(v) = variant else {
            let mut stmts = self.destructure_decl(p, e, false, line);
            let _ = else_b;
            let b = self.ast.new_node(
                NodeKind::Block {
                    stmts: std::mem::take(&mut stmts),
                    tail: Some(then_b),
                    broken_at: -1,
                },
                line,
            );
            return self.ast.finish(b, self.prev_loc());
        };
        let binders = Self::binders_of(p);
        let binder = if binders.is_empty() {
            String::new()
        } else {
            self.temp_name()
        };
        let stmts = if binders.is_empty() {
            Vec::new()
        } else {
            self.binder_decls(p, &binder, false)
        };
        let pat_at = match p {
            DPat::Adt { at, .. } => *at,
            _ => line,
        };
        let vid = self.ident_node(&v, pat_at);
        let body = self.ast.new_node(
            NodeKind::Block {
                stmts,
                tail: Some(then_b),
                broken_at: -1,
            },
            line,
        );
        let body = self.ast.finish(body, self.prev_loc());
        let other = match else_b {
            Some(eb) => eb,
            None => {
                let b = self.ast.new_node(
                    NodeKind::Block {
                        stmts: Vec::new(),
                        tail: None,
                        broken_at: -1,
                    },
                    line,
                );
                self.ast.finish(b, self.prev_loc())
            }
        };
        let arm = |pat: Pattern, body: NodeId| MatchArm {
            pat: Some(pat),
            body: Some(body),
            expansion: None,
            generated: false,
            variants: Vec::new(),
            binder: None,
            ranges: Vec::new(),
        };
        let arms = vec![
            arm(
                Pattern {
                    is_wildcard: false,
                    items: vec![PatItem {
                        lo: vid,
                        hi: None,
                        variant_owner: None,
                    }],
                    by_ref: false,
                    binder,
                    at: pat_at,
                    binder_at: pat_at,
                },
                body,
            ),
            arm(
                Pattern {
                    is_wildcard: true,
                    items: Vec::new(),
                    by_ref: false,
                    binder: String::new(),
                    at: line,
                    binder_at: line,
                },
                other,
            ),
        ];
        let m = self
            .ast
            .new_node(NodeKind::MatchExpr { scrutinee: e, arms }, line);
        self.ast.finish(m, self.prev_loc())
    }

    /// A `for` binder (§6.5): the name the loop binds, and the declarations
    /// its body starts with (those of a pattern's binders).
    pub fn parse_for_binder(&mut self) -> (String, Vec<NodeId>) {
        if !self.starts_destructure() {
            return (self.expect_ident_context("for binding"), Vec::new());
        }
        let p = self.parse_destructure();
        let t = self.temp_name();
        let decls = self.binder_decls(&p, &t, false);
        (t, decls)
    }

    /// `if let p = e { … } else …`, after the `if`.
    pub fn parse_if_let(&mut self, line: Line) -> NodeId {
        self.advance();
        let p = self.parse_destructure();
        self.expect_context(TType::Assign, "if let");
        let e = self.parse_expr_no_struct_lit();
        let then_b = self.parse_block_expr();
        let else_b = if self.lex.token == TType::Else {
            self.advance();
            if self.lex.token == TType::If {
                Some(self.parse_if())
            } else {
                Some(self.parse_block_expr())
            }
        } else {
            None
        };
        self.if_let(&p, e, then_b, else_b, line)
    }
}
