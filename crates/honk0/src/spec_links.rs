//! Every acceptance case's `spec` entries must name a heading in `docs/design/`
//! (testing.md): `docs/design/<file>.md#<section>` resolves when the file has a
//! heading whose first word, less a trailing '.', is exactly `<section>`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rayon::prelude::*;

use crate::baseline::Failure;
use crate::frontmatter::{Frontmatter, split_frontmatter};

/// The section numbers (`7.1`, `3.10`, `14`) a design document's headings declare.
fn heading_sections(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix('#')?.trim_start_matches('#');
            let word = rest.split_whitespace().next()?;
            Some(word.trim_end_matches('.').to_string())
        })
        .collect()
}

/// What is wrong with a case's tool-case form (testing.md, "Tool cases"):
/// a tool case lives under `tests/tools/`, has a `command`, and has the
/// `wrong_` control of each comparison the runner makes (the status always,
/// stdout, stderr and the writes when given); only a tool case has the
/// tool-case keys.
fn tool_form_error(path: &Path, repo_root: &Path, fm: &Frontmatter) -> Option<String> {
    if fm.expect.as_deref() != Some("tool") {
        let keys = fm.tool_keys();
        return (!keys.is_empty()).then(|| {
            format!(
                "{} only for a tool case (expect: \"tool\")",
                if keys.len() == 1 {
                    format!("key {} is", keys[0])
                } else {
                    format!("keys {} are", keys.join(", "))
                }
            )
        });
    }
    let rel = path.strip_prefix(repo_root).unwrap_or(path);
    if !rel.starts_with("tests/tools") {
        return Some("a tool case lives under tests/tools/".into());
    }
    if fm.command.as_ref().is_none_or(Vec::is_empty) {
        return Some("a tool case needs a command".into());
    }
    let controls = [
        ("exit", true, fm.wrong_exit.is_some()),
        ("stdout", fm.stdout.is_some(), fm.wrong_stdout.is_some()),
        ("stderr", fm.stderr.is_some(), fm.wrong_stderr.is_some()),
        ("writes", fm.writes.is_some(), fm.wrong_writes.is_some()),
    ];
    controls
        .iter()
        .find(|(_, compared, control)| *compared && !*control)
        .map(|(k, _, _)| format!("a tool case comparing {k} needs wrong_{k}"))
}

fn check_one(
    path: &Path,
    repo_root: &Path,
    docs: &Mutex<HashMap<String, Option<Vec<String>>>>,
) -> Vec<Failure> {
    // An unreadable file or unparseable frontmatter is the case's own form,
    // which no baseline excuses (testing.md), so it is fatal here.
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return vec![Failure::fatal(path, format!("{}: {e}", path.display()))],
    };
    let fm = match split_frontmatter(&src) {
        Ok(fm) => fm,
        Err(e) => {
            return vec![Failure::fatal(
                path,
                format!("{}: frontmatter error: {e}", path.display()),
            )];
        }
    };
    let in_tests = path
        .strip_prefix(repo_root)
        .unwrap_or(path)
        .starts_with("tests");
    if in_tests && !fm.present {
        return vec![Failure::fatal(
            path,
            format!("{}: an acceptance case needs frontmatter", path.display()),
        )];
    }
    if in_tests
        && !matches!(
            fm.expect.as_deref(),
            Some("ok" | "reject" | "helper" | "tool")
        )
    {
        return vec![Failure::fatal(
            path,
            format!(
                "{}: expect must be \"ok\", \"reject\", \"helper\", or \"tool\"",
                path.display()
            ),
        )];
    }
    if in_tests && let Some(why) = tool_form_error(path, repo_root, &fm) {
        return vec![Failure::fatal(path, format!("{}: {why}", path.display()))];
    }
    if in_tests
        && fm.expect.as_deref() == Some("reject")
        && !matches!(fm.phase.as_deref(), Some("parse" | "typecheck" | "proof"))
    {
        return vec![Failure::fatal(
            path,
            format!(
                "{}: a rejection case's phase must be \"parse\", \"typecheck\", or \"proof\"",
                path.display()
            ),
        )];
    }
    if in_tests && !fm.unknown.is_empty() {
        return vec![Failure::fatal(
            path,
            format!(
                "{}: unknown frontmatter key {}",
                path.display(),
                fm.unknown.join(", ")
            ),
        )];
    }
    if in_tests && fm.expect.as_deref() == Some("reject") && fm.counterpart.is_none() {
        return vec![Failure::fatal(
            path,
            format!("{}: rejection case has no counterpart", path.display()),
        )];
    }
    if let Some(w) = &fm.wrong_stderr
        && w.lines().all(|l| l.trim().is_empty())
    {
        return vec![Failure::fatal(
            path,
            format!("{}: wrong_stderr has no line to match", path.display()),
        )];
    }
    let is_test = path
        .strip_prefix(repo_root)
        .unwrap_or(path)
        .starts_with("tests");
    let mut errs = Vec::new();
    if is_test && fm.present && fm.specs.is_empty() {
        errs.push(format!("{}: frontmatter has no spec entry", path.display()));
    }
    for spec in &fm.specs {
        let Some((doc, section)) = spec.split_once('#') else {
            errs.push(format!("{}: spec `{spec}` has no #section", path.display()));
            continue;
        };
        if !doc.starts_with("docs/design/") || doc.split('/').any(|c| c == "..") {
            errs.push(format!(
                "{}: spec `{spec}` is outside docs/design/",
                path.display()
            ));
            continue;
        }
        let sections = {
            let mut cache = docs.lock().expect("spec doc cache");
            cache
                .entry(doc.to_string())
                .or_insert_with(|| {
                    std::fs::read_to_string(repo_root.join(doc))
                        .ok()
                        .map(|t| heading_sections(&t))
                })
                .clone()
        };
        match sections {
            None => errs.push(format!(
                "{}: spec file `{doc}` does not exist",
                path.display()
            )),
            Some(s) if !s.iter().any(|h| h == section) => errs.push(format!(
                "{}: spec `{spec}` names no heading `{section}` in {doc}",
                path.display()
            )),
            Some(_) => {}
        }
    }
    errs.into_iter().map(|m| Failure::fatal(path, m)).collect()
}

/// The spec-link failures across a suite's files.
pub fn check_spec_links(repo_root: &Path, files: &[PathBuf]) -> Vec<Failure> {
    let docs = Mutex::new(HashMap::new());
    files
        .par_iter()
        .flat_map(|p| check_one(p, repo_root, &docs))
        .collect()
}
