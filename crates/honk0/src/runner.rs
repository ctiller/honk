use rayon::prelude::*;
use std::path::{Path, PathBuf};

use crate::ast::Ast;
use crate::frontmatter::{Frontmatter, split_frontmatter};
use crate::loader::parse_program;

fn collect_honk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_honk_files(&p, out);
            } else if p.is_file() && p.extension().is_some_and(|ext| ext == "honk") {
                out.push(p);
            }
        }
    }
}

pub fn check_file_parse(
    path: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<(Frontmatter, Ast), String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let fm = split_frontmatter(&src)
        .map_err(|e| format!("{}: frontmatter error: {}", path.display(), e))?;
    let mut ast = Ast::new();
    parse_program(path, &src, &mut ast, stdlib_dirs);
    Ok((fm, ast))
}

pub fn verify_test_file_parse(
    path: &Path,
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<(), String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    verify_source_parse(path, &src, repo_root, stdlib_dirs)
}

pub fn verify_source_parse(
    path: &Path,
    src: &str,
    _repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<(), String> {
    let fm = split_frontmatter(src)
        .map_err(|e| format!("{}: frontmatter error: {}", path.display(), e))?;
    let mut ast = Ast::new();
    parse_program(path, src, &mut ast, stdlib_dirs);

    if fm.expect.as_deref() == Some("reject") && fm.phase.as_deref() == Some("parse") {
        let msg = fm.message.as_deref().unwrap_or("");
        if ast.diagnostics.is_empty() {
            return Err(format!(
                "{}: expected parse rejection '{}', but parsed cleanly",
                path.display(),
                msg
            ));
        }
        let d = &ast.diagnostics[0];
        if let Some(exp_line) = fm.line
            && d.line != exp_line
        {
            return Err(format!(
                "{}: expected parse error at line {}, got {}:{}: {}",
                path.display(),
                exp_line,
                d.line,
                d.col,
                d.message
            ));
        }
        if let Some(exp_col) = fm.column
            && d.col != exp_col
        {
            return Err(format!(
                "{}: expected parse error at column {}, got {}:{}: {}",
                path.display(),
                exp_col,
                d.line,
                d.col,
                d.message
            ));
        }
        if let Some(exp_msg) = fm.message.as_deref()
            && !d.message.contains(exp_msg)
        {
            return Err(format!(
                "{}: expected error message containing {:?}, got {:?}",
                path.display(),
                exp_msg,
                d.message
            ));
        }
        Ok(())
    } else if fm.expect.as_deref() == Some("reject") && fm.phase.as_deref() == Some("typecheck") {
        if !ast.diagnostics.is_empty() {
            let d = &ast.diagnostics[0];
            return Err(format!(
                "{}: phase is 'typecheck' but failed in parse phase at {}:{}: {}",
                path.display(),
                d.line,
                d.col,
                d.message
            ));
        }
        Ok(())
    } else {
        if !ast.diagnostics.is_empty() {
            let d = &ast.diagnostics[0];
            return Err(format!(
                "{}: expected ok, got parse error at {}:{}: {}",
                path.display(),
                d.line,
                d.col,
                d.message
            ));
        }
        Ok(())
    }
}

pub fn run_parse_suite(
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<(usize, usize), Vec<String>> {
    let mut files = Vec::new();
    collect_honk_files(&repo_root.join("tests"), &mut files);
    collect_honk_files(&repo_root.join("stdlib"), &mut files);
    files.sort();

    let results: Vec<Result<bool, String>> = files
        .par_iter()
        .map(|path| {
            let src = match std::fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => return Err(format!("{}: {}", path.display(), e)),
            };
            let fm = match split_frontmatter(&src) {
                Ok(fm) => fm,
                Err(e) => return Err(format!("{}: frontmatter error: {}", path.display(), e)),
            };
            let is_parse_reject =
                fm.expect.as_deref() == Some("reject") && fm.phase.as_deref() == Some("parse");

            verify_test_file_parse(path, repo_root, stdlib_dirs).map(|()| is_parse_reject)
        })
        .collect();

    let mut total_checked = 0;
    let mut parse_reject_verified = 0;
    let mut failures = Vec::new();

    for res in results {
        total_checked += 1;
        match res {
            Ok(is_reject) => {
                if is_reject {
                    parse_reject_verified += 1;
                }
            }
            Err(e) => {
                failures.push(e);
            }
        }
    }

    if failures.is_empty() {
        Ok((total_checked, parse_reject_verified))
    } else {
        Err(failures)
    }
}
