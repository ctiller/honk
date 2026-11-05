//! Every acceptance case's `spec` entries must name a heading in `docs/design/`
//! (testing.md): `docs/design/<file>.md#<section>` resolves when the file has a
//! heading whose first word, less a trailing '.', is exactly `<section>`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rayon::prelude::*;

use crate::baseline::Failure;
use crate::frontmatter::split_frontmatter;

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

fn check_one(
    path: &Path,
    repo_root: &Path,
    docs: &Mutex<HashMap<String, Option<Vec<String>>>>,
) -> Vec<Failure> {
    let Ok(src) = std::fs::read_to_string(path) else {
        return Vec::new(); // the suite itself reports unreadable files
    };
    let Ok(fm) = split_frontmatter(&src) else {
        return Vec::new(); // and frontmatter errors
    };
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
        if !doc.starts_with("docs/design/") {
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
