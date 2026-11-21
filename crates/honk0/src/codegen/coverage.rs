//! Experimental source counters. The inventory precedes optimization; sites
//! without emitted counters remain explicitly unmeasured. This is not yet a
//! coverage-preserving IR pass: optimized-away sites cannot be called covered.
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

use crate::ast::{Ast, NodeKind};
use crate::diag::Line;
use crate::token::TType;
use crate::toolchain::fnv1a_hex16;

use super::CodeGen;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    file: String,
    line: usize,
    column: usize,
    kind: &'static str,
}

pub struct SourceCoverage {
    sites: BTreeMap<Site, usize>,
    emitted: Vec<bool>,
    origins: BTreeMap<Site, &'static str>,
    sources: Vec<(String, String)>,
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// Walk syntax children, not references into callee declarations. Nested
// function bodies are classified independently through ast.functions.
fn mark_subtree(ast: &Ast, root: usize, marked: &mut HashSet<usize>) {
    let mut todo = vec![root];
    while let Some(id) = todo.pop() {
        if marked.insert(id) {
            crate::clone::walk::children(ast, id, |child| todo.push(child));
        }
    }
}

fn source_origin(ast: &Ast, line: Line, origin: &'static str) -> &'static str {
    let Some((path, source)) = ast.sources.get(line.file_idx) else {
        return "unknown";
    };
    if ast.surface.synthetic_file == Some(line.file_idx) {
        return "generated";
    }
    if path.starts_with('<') || line.line == 0 || line.col == 0 {
        return "unknown";
    }
    if source
        .lines()
        .nth(line.line - 1)
        .and_then(|text| crate::diag::byte_of_col(text, line.col))
        .is_none()
    {
        return "unknown";
    }
    origin
}

// Generated source labels are virtual coverage paths. Keep them distinct from
// every real source path, including a user file matching the loader's label.
fn source_name(ast: &Ast, file_idx: usize) -> String {
    let Some((path, _)) = ast.sources.get(file_idx) else {
        return format!("<unknown-source:{file_idx}>");
    };
    if ast.surface.synthetic_file != Some(file_idx) {
        return path.clone();
    }
    let mut name = "<programs>".to_string();
    let mut suffix = 0;
    while ast
        .sources
        .iter()
        .enumerate()
        .any(|(i, (path, _))| i != file_idx && *path == name)
    {
        suffix += 1;
        name = format!("<programs:{suffix}>");
    }
    name
}

impl SourceCoverage {
    pub fn inventory(ast: &Ast) -> Self {
        let mut out = Self {
            sites: BTreeMap::new(),
            emitted: Vec::new(),
            origins: BTreeMap::new(),
            sources: ast
                .sources
                .iter()
                .enumerate()
                .map(|(i, (_, s))| (source_name(ast, i), fnv1a_hex16(s.as_bytes())))
                .collect(),
        };
        let mut ghost = HashSet::new();
        let mut generated = HashSet::new();
        for f in &ast.functions {
            if f.is_proof || f.is_spec || f.is_property {
                if let Some(body) = f.body {
                    mark_subtree(ast, body, &mut ghost);
                }
                for contract in &f.contracts {
                    mark_subtree(ast, contract.expr, &mut ghost);
                }
            }
            if let Some(body) = f.by_block {
                mark_subtree(ast, body, &mut ghost);
            }
        }
        for (id, node) in ast.nodes.iter().enumerate() {
            if matches!(
                node.kind,
                NodeKind::AssertStmt { .. }
                    | NodeKind::ContractStmt(_)
                    | NodeKind::CalcStmt(_)
                    | NodeKind::RevealStmt { .. }
            ) {
                mark_subtree(ast, id, &mut ghost);
            }
        }
        for (_, binding) in ast.surface.main_args.values() {
            for &stmt in binding {
                mark_subtree(ast, stmt, &mut generated);
            }
        }
        let origin = |id| match (ghost.contains(&id), generated.contains(&id)) {
            (true, true) => "unknown",
            (true, false) => "ghost",
            (false, true) => "generated",
            _ => "runtime",
        };
        let mut add = |line, kind, origin| {
            let key = Self::key(ast, line, kind);
            let origin = source_origin(ast, line, origin);
            out.origins
                .entry(key.clone())
                .and_modify(|old| {
                    if *old != origin {
                        *old = "unknown";
                    }
                })
                .or_insert(origin);
            out.sites.insert(key, 0);
        };
        for f in &ast.functions {
            if f.body.is_some() && !f.is_extern && !f.is_proof && !f.is_spec && !f.is_property {
                add(f.line, "function", "runtime");
            }
        }
        for h in &ast.handlers {
            for m in &h.members {
                add(m.line, "function", "runtime");
            }
        }
        for (id, node) in ast.nodes.iter().enumerate() {
            match &node.kind {
                NodeKind::Block { stmts, .. } => {
                    for &n in stmts {
                        if !matches!(
                            ast.nodes[n].kind,
                            NodeKind::FnDecl(_)
                                | NodeKind::StructDecl(_)
                                | NodeKind::EnumDecl(_)
                                | NodeKind::AliasDecl(_)
                                | NodeKind::EffectDecl(_)
                                | NodeKind::HandlerDecl(_)
                                | NodeKind::AssertStmt { .. }
                                | NodeKind::ContractStmt(_)
                                | NodeKind::CalcStmt(_)
                                | NodeKind::RevealStmt { .. }
                        ) {
                            add(ast.nodes[n].line, "statement", origin(n));
                        }
                    }
                }
                NodeKind::IfExpr { cond, .. } | NodeKind::While { cond, .. } => {
                    add(ast.nodes[*cond].line, "true", origin(id));
                    add(ast.nodes[*cond].line, "false", origin(id));
                }
                NodeKind::ForLoop { .. } => {
                    add(node.line, "loop_entered", origin(id));
                    add(node.line, "loop_exhausted", origin(id));
                }
                NodeKind::Binary {
                    op: TType::AndAnd | TType::OrOr,
                    ..
                } => {
                    add(node.line, "rhs_entered", origin(id));
                    add(node.line, "rhs_skipped", origin(id));
                }
                NodeKind::MatchExpr { arms, .. } => {
                    for arm in arms {
                        if let Some(pattern) = &arm.pat {
                            add(pattern.at, "match_arm", origin(id));
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, value) in out.sites.values_mut().enumerate() {
            *value = id;
        }
        out.emitted.resize(out.sites.len(), false);
        out
    }

    fn key(ast: &Ast, line: Line, kind: &'static str) -> Site {
        Site {
            file: source_name(ast, line.file_idx),
            line: line.line,
            column: line.col,
            kind,
        }
    }

    fn counter(&mut self, ast: &Ast, line: Line, kind: &'static str) -> Option<usize> {
        let id = *self.sites.get(&Self::key(ast, line, kind))?;
        self.emitted[id] = true;
        Some(id)
    }

    pub fn manifest(&self) -> String {
        let files = self
            .sources
            .iter()
            .map(|(p, h)| format!("{{\"path\":{},\"fnv1a64\":{}}}", quoted(p), quoted(h)))
            .collect::<Vec<_>>()
            .join(",");
        let sites = self.sites.iter().map(|(s, id)| format!(
            "{{\"id\":{id},\"file\":{},\"line\":{},\"column\":{},\"kind\":{},\"emitted\":{},\"origin\":{}}}",
            quoted(&s.file), s.line, s.column, quoted(s.kind), self.emitted[*id], quoted(self.origins[s])
        )).collect::<Vec<_>>().join(",");
        format!(
            "{{\"version\":1,\"scope\":\"inventoried sites with explicit origin; unemitted sites remain unmeasured\",\"files\":[{files}],\"sites\":[{sites}]}}"
        )
    }
}

impl CodeGen<'_> {
    pub fn coverage_hit(&mut self, line: Line, kind: &'static str) {
        if let Some(cov) = &mut self.coverage
            && let Some(id) = cov.counter(self.ast, line, kind)
        {
            self.l(format!("honk_cov_hit({id});"));
        }
    }

    pub fn coverage_truth(&mut self, line: Line, value: String) -> String {
        self.coverage_choice(line, value, "true", "false")
    }

    pub fn coverage_short_circuit(&mut self, line: Line, value: String) -> String {
        self.coverage_choice(line, value, "rhs_entered", "rhs_skipped")
    }

    pub fn coverage_loop(&mut self, line: Line, value: String) -> String {
        self.coverage_choice(line, value, "loop_entered", "loop_exhausted")
    }

    fn coverage_choice(
        &mut self,
        line: Line,
        value: String,
        yes_kind: &'static str,
        no_kind: &'static str,
    ) -> String {
        if let Some(cov) = &mut self.coverage
            && let (Some(yes), Some(no)) = (
                cov.counter(self.ast, line, yes_kind),
                cov.counter(self.ast, line, no_kind),
            )
        {
            return format!("honk_cov_truth({yes}, {no}, !!({value}))");
        }
        value
    }

    pub fn coverage_init(&self) -> &'static str {
        if self.coverage.is_some() {
            "    honk_cov_init();\n"
        } else {
            ""
        }
    }

    pub fn coverage_cleanup(&self) -> &'static str {
        if self.coverage.is_some() {
            " gs_coverage_close(honk_cov_state); honk_cov_state = NULL;"
        } else {
            ""
        }
    }

    pub fn emit_coverage_runtime(&mut self) {
        let Some(cov) = &self.coverage else {
            return;
        };
        let manifest = cov.manifest();
        let (size, bytes) = Self::bytes_init(manifest.as_bytes());
        let count = cov.sites.len();
        let len = manifest.len();
        let _ = writeln!(
            self.head,
            r#"
static const unsigned char honk_cov_manifest[{size}] = {bytes};
static void *honk_cov_state;
static void honk_cov_init(void) {{
    honk_cov_state = gs_coverage_open(honk_cov_manifest, {len}, {count});
}}
static GS_UNUSED void honk_cov_hit(size_t id) {{
    gs_coverage_hit(honk_cov_state, id);
}}
static GS_UNUSED int honk_cov_truth(size_t yes, size_t no, int value) {{
    honk_cov_hit(value ? yes : no); return value;
}}
"#
        );
    }
}
