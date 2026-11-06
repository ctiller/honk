//! A rejection test's `counterpart` is a valid program that compiles
//! (testing.md): it must be an existing suite root with `expect: "ok"`, and
//! the run checks it like any other root, so it is not baselined unless the
//! rejection case is too.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::baseline::{Baseline, Failure, rel_path};
use crate::frontmatter::split_frontmatter;

fn check_one(
    path: &Path,
    root: &Path,
    roots: &HashSet<String>,
    baseline: &Baseline,
) -> Option<Failure> {
    let src = std::fs::read_to_string(path).ok()?;
    let fm = split_frontmatter(&src).ok()?;
    if fm.expect.as_deref() != Some("reject") {
        return None;
    }
    let cp = fm.counterpart.as_deref()?;
    let here = path.display();
    if !roots.contains(cp) {
        return Some(Failure::fatal(
            path,
            format!("{here}: counterpart `{cp}` is not an existing suite root"),
        ));
    }
    if baseline.is_listed(cp) && !baseline.is_listed(&rel_path(root, path)) {
        return Some(Failure::fatal(
            path,
            format!(
                "{here}: counterpart `{cp}` is a baselined case; it must compile, or this case be baselined too"
            ),
        ));
    }
    let ok = std::fs::read_to_string(root.join(cp))
        .ok()
        .and_then(|t| split_frontmatter(&t).ok())
        .is_some_and(|f| f.expect.as_deref() == Some("ok"));
    (!ok).then(|| {
        Failure::fatal(
            path,
            format!("{here}: counterpart `{cp}` must have `expect: \"ok\"`"),
        )
    })
}

pub fn check_counterparts(root: &Path, files: &[PathBuf], baseline: &Baseline) -> Vec<Failure> {
    let roots: HashSet<String> = files.iter().map(|f| rel_path(root, f)).collect();
    files
        .par_iter()
        .filter_map(|p| check_one(p, root, &roots, baseline))
        .collect()
}
