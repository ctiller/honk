use rayon::prelude::*;
use std::path::{Path, PathBuf};

use crate::ast::Ast;
use crate::baseline::{Baseline, Failure, SuiteStats};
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

/// The phase after which `check --dump-after` prints the program (a honk0
/// debugging aid, not contract): parse (names resolved), erase,
/// lower_effects, typecheck, optimize, or bce.
pub static DUMP_AFTER: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Functions `check` treats as broken while it looks for further errors:
/// a call of one is abandoned silently, so each error found after the
/// first stands on its own (tools §7.2).
pub static SKIP_FNS: std::sync::Mutex<Vec<crate::ast::FnId>> = std::sync::Mutex::new(Vec::new());

/// The innermost function whose declaration spans diagnostic `d`.
pub fn function_at(ast: &Ast, d: &crate::diag::Diagnostic) -> Option<crate::ast::FnId> {
    let mut best: Option<crate::ast::FnId> = None;
    for (f, sf) in ast.functions.iter().enumerate() {
        if sf.line.line == 0
            || sf.body.is_none()
            || sf.line.file_idx != d.file_idx
            || d.line < sf.line.line
            || d.line > sf.end.line
        {
            continue;
        }
        if best.is_none_or(|b| ast.functions[b].line.line <= sf.line.line) {
            best = Some(f);
        }
    }
    best
}

/// The phases `--dump-after` names; `resolve` is the same point as `parse`.
pub const DUMP_PHASES: [&str; 7] = [
    "parse",
    "resolve",
    "erase",
    "lower_effects",
    "typecheck",
    "optimize",
    "bce",
];

fn dump_after(ast: &Ast, phase: &str) {
    let Some(want) = DUMP_AFTER.get() else {
        return;
    };
    let want = if want == "resolve" {
        "parse"
    } else {
        want.as_str()
    };
    if want == phase {
        let mut s = String::new();
        crate::dump::dump_ast(ast, &mut s);
        print!("{s}");
        // (The dump is what was asked for: later phases would only delay it.)
        use std::io::Write;
        let _ = std::io::stdout().flush();
        std::process::exit(0);
    }
}

/// Phase timings on stderr when `HONK0_TIME` is set.
pub struct Lap(Option<std::time::Instant>);

impl Lap {
    pub fn new() -> Self {
        Lap(std::env::var_os("HONK0_TIME").map(|_| std::time::Instant::now()))
    }
    pub fn mark(&mut self, what: &str) {
        if let Some(t) = self.0 {
            eprintln!(
                "time {what}: {:.1} ms{}",
                t.elapsed().as_secs_f64() * 1e3,
                mem_status()
            );
            self.0 = Some(std::time::Instant::now());
        }
    }
}

/// The process's peak and current resident size, for `HONK0_TIME`.
pub fn mem_status() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |k: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(k))
            .map_or(String::new(), |v| v.trim().to_string())
    };
    format!(" (hwm {}, rss {})", field("VmHWM:"), field("VmRSS:"))
}

impl Default for Lap {
    fn default() -> Self {
        Self::new()
    }
}

pub fn check_file_parse(
    path: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<(Frontmatter, Ast), String> {
    check_files_parse(std::slice::from_ref(&path.to_path_buf()), stdlib_dirs)
}

/// Parses the files of one command line as one program (tools §7.1).
pub fn check_files_parse(
    files: &[PathBuf],
    stdlib_dirs: &[PathBuf],
) -> Result<(Frontmatter, Ast), String> {
    let (path, extras) = files.split_first().ok_or("error: no input file")?;
    let path = path.as_path();
    let src = std::fs::read_to_string(path).map_err(|e| crate::cli::read_error(path, &e))?;
    // A malformed frontmatter is a rejection the loader reports at 1:1.
    let fm = split_frontmatter(&src).unwrap_or_default();
    let mut ast = Ast::new();
    crate::loader::parse_program_files(path, &src, extras, &mut ast, stdlib_dirs);
    Ok((fm, ast))
}

pub fn check_file(
    path: &Path,
    stdlib_dirs: &[PathBuf],
    library: bool,
    nomain: bool,
) -> Result<(Frontmatter, Ast), String> {
    let files = [path.to_path_buf()];
    check_files(&files, stdlib_dirs, library, nomain)
}

/// Checks the files of one command line as one program: the first names
/// the package root, the rest are modules of it (tools §7.1).
pub fn check_files(
    files: &[PathBuf],
    stdlib_dirs: &[PathBuf],
    library: bool,
    nomain: bool,
) -> Result<(Frontmatter, Ast), String> {
    let (path, extras) = files.split_first().ok_or("error: no input file")?;
    let path = path.as_path();
    let src = std::fs::read_to_string(path).map_err(|e| crate::cli::read_error(path, &e))?;
    // A malformed frontmatter is a rejection the loader reports at 1:1.
    let fm = split_frontmatter(&src).unwrap_or_default();
    let mut ast = Ast::new();
    let mut lap = Lap::new();
    if crate::loader::parse_program_files(path, &src, extras, &mut ast, stdlib_dirs) {
        lap.mark("parse");
        // A run that skips functions only looks for their later errors: the
        // program without them is never optimized or built.
        let skipping = !SKIP_FNS.lock().unwrap().is_empty();
        for &f in SKIP_FNS.lock().unwrap().iter() {
            if f < ast.functions.len() {
                ast.functions[f].broken = true;
                ast.functions[f].broken_sig = true;
            }
        }
        dump_after(&ast, "parse");
        let replay = crate::loader::SourceReplay::capture(&ast);
        crate::erase_proofs::erase_proofs(&mut ast);
        dump_after(&ast, "erase");
        if ast.diagnostics.is_empty() {
            crate::lower_effects::lower_effects(&mut ast);
        }
        lap.mark("lower_effects");
        dump_after(&ast, "lower_effects");
        if ast.diagnostics.is_empty() {
            crate::typecheck::typecheck_program(&mut ast, &replay, library, nomain);
        }
        drop(replay);
        lap.mark("typecheck");
        dump_after(&ast, "typecheck");
        if ast.diagnostics.is_empty() && !skipping {
            crate::optimize::Optimizer::run(&mut ast, 2);
            lap.mark("optimize");
            dump_after(&ast, "optimize");
            let mut bce = crate::bce::Bce::new(&mut ast);
            bce.run_all();
            if !bce.checkfree_fails.is_empty() {
                let err = bce.checkfree_error();
                ast.diagnostics.extend(err.diags);
            }
            lap.mark("bce");
            dump_after(&ast, "bce");
        }
        if !skipping {
            crate::global_eval::resolve_embed_paths(path, &src, &mut ast);
        }
        if ast.diagnostics.is_empty() && !library && !skipping {
            crate::global_eval::eval_global_initializers(path, &src, &mut ast);
            lap.mark("global_eval");
        }
    } else {
        crate::erase_proofs::collect_sorries(&mut ast);
    }
    Ok((fm, ast))
}

pub fn verify_test_file_typecheck(
    path: &Path,
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<bool, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    verify_source_typecheck(path, &src, repo_root, stdlib_dirs)
}

pub fn verify_source_typecheck(
    path: &Path,
    src: &str,
    _repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<bool, String> {
    let fm = split_frontmatter(src)
        .map_err(|e| format!("{}: frontmatter error: {}", path.display(), e))?;
    if fm.expect.as_deref() == Some("tool") {
        // A tool case runs as its command says, in a full run alone.
        return Ok(false);
    }
    let mut ast = Ast::new();
    parse_program(path, src, &mut ast, stdlib_dirs);

    let expect = fm.expect.as_deref();
    let phase = fm.phase.as_deref();
    if expect == Some("helper") {
        if !ast.diagnostics.is_empty() {
            let d = &ast.diagnostics[0];
            return Err(format!(
                "{}: helper failed in parse phase at {}:{}: {}",
                path.display(),
                d.line,
                d.col,
                d.message
            ));
        }
        return Ok(false);
    }

    if expect == Some("reject") && phase == Some("parse") {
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
            && !d.text.contains(exp_msg)
            && !d.related.iter().any(|r| r.message.contains(exp_msg))
        {
            return Err(format!(
                "{}: expected error message containing {:?}, got {:?}",
                path.display(),
                exp_msg,
                d.message
            ));
        }
        return Ok(true);
    }

    if !ast.diagnostics.is_empty() {
        let d = &ast.diagnostics[0];
        return Err(format!(
            "{}: unexpected parse error at {}:{}: {}",
            path.display(),
            d.line,
            d.col,
            d.message
        ));
    }

    if src.contains("\n// parse-only:") || src.starts_with("// parse-only:") {
        return Ok(false);
    }

    let is_stdlib = !fm.present;
    let replay = crate::loader::SourceReplay::capture(&ast);
    crate::erase_proofs::erase_proofs(&mut ast);
    if ast.diagnostics.is_empty() {
        crate::lower_effects::lower_effects(&mut ast);
    }
    if ast.diagnostics.is_empty() {
        crate::typecheck::typecheck_program(&mut ast, &replay, false, is_stdlib);
    }
    drop(replay);
    if ast.diagnostics.is_empty() {
        let has_bce = src.contains("// bce:");
        crate::optimize::Optimizer::run(&mut ast, if has_bce { 1 } else { 2 });
        let mut bce = crate::bce::Bce::new(&mut ast);
        bce.run_all();
        if !bce.checkfree_fails.is_empty() {
            let err = bce.checkfree_error();
            ast.diagnostics.extend(err.diags);
        } else if has_bce {
            let fails = bce.verify_annotations();
            if fails > 0 {
                return Err(format!(
                    "{}: bce-test: {} annotation failure(s)",
                    path.display(),
                    fails
                ));
            }
        }
    }

    crate::global_eval::resolve_embed_paths(path, src, &mut ast);
    if expect == Some("reject") && ast.diagnostics.is_empty() {
        crate::global_eval::eval_global_initializers(path, src, &mut ast);
    }
    if expect == Some("reject") && (phase == Some("typecheck") || phase == Some("proof")) {
        if phase == Some("proof") {
            return Ok(false);
        }
        let msg = fm.message.as_deref().unwrap_or("");
        if ast.diagnostics.is_empty() {
            return Err(format!(
                "{}: expected {:?} rejection '{}', but typechecked cleanly",
                path.display(),
                phase.unwrap_or("typecheck"),
                msg
            ));
        }
        let d = &ast.diagnostics[0];
        if let Some(exp_line) = fm.line
            && d.line != exp_line
        {
            return Err(format!(
                "{}: expected error at line {}, got {}:{}: {}",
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
                "{}: expected error at column {}, got {}:{}: {}",
                path.display(),
                exp_col,
                d.line,
                d.col,
                d.message
            ));
        }
        if let Some(exp_msg) = fm.message.as_deref()
            && !d.message.contains(exp_msg)
            && !d.text.contains(exp_msg)
            && !d.related.iter().any(|r| r.message.contains(exp_msg))
        {
            return Err(format!(
                "{}: expected error message containing {:?}, got {:?}",
                path.display(),
                exp_msg,
                d.message
            ));
        }
        Ok(true)
    } else {
        if !ast.diagnostics.is_empty() {
            let d = &ast.diagnostics[0];
            return Err(format!(
                "{}: expected ok, got typecheck error at {}:{}: {}",
                path.display(),
                d.line,
                d.col,
                d.message
            ));
        }
        Ok(false)
    }
}

pub fn collect_suite_files(repo_root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_honk_files(&repo_root.join("tests"), &mut files);
    let mut stdlib_files = Vec::new();
    collect_honk_files(&repo_root.join("stdlib"), &mut stdlib_files);
    for p in stdlib_files {
        let is_submodule = p.parent().is_some_and(|dir| {
            let pkg_name = dir.file_name().and_then(|n| n.to_str());
            let mod_file = pkg_name.map(|pkg| format!("{pkg}.honk"));
            let is_mod = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "mod.honk" || Some(n) == mod_file.as_deref());
            !is_mod
                && (dir.join("mod.honk").is_file()
                    || mod_file.as_deref().is_some_and(|mf| {
                        dir.join(mf).is_file()
                            || dir.parent().is_some_and(|gp| gp.join(mf).is_file())
                    }))
        });
        if !is_submodule {
            files.push(p);
        }
    }
    files.sort();
    files
}

/// The baseline for a run, and the rule failures every mode reports
/// (spec links, counterparts).
pub fn load_rules(
    repo_root: &Path,
    native: bool,
    files: &[PathBuf],
) -> Result<(Baseline, Vec<Failure>), Vec<String>> {
    let suite = collect_suite_files(repo_root);
    let baseline = Baseline::load(repo_root, native, &suite)?;
    let mut failures = crate::spec_links::check_spec_links(repo_root, files);
    failures.extend(crate::counterpart::check_counterparts(repo_root, &suite));
    Ok((baseline, failures))
}

/// Folds per-file results (in `files` order) into failures and counts.
fn tally(
    files: &[PathBuf],
    results: Vec<Result<bool, String>>,
    failures: &mut Vec<Failure>,
) -> (usize, usize) {
    let mut rejected = 0;
    for (path, res) in files.iter().zip(results) {
        match res {
            Ok(true) => rejected += 1,
            Ok(false) => {}
            Err(e) => failures.push(Failure::new(path, e)),
        }
    }
    (files.len(), rejected)
}

pub fn run_typecheck_suite(
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
) -> Result<SuiteStats, Vec<String>> {
    let files = collect_suite_files(repo_root);
    let (baseline, mut failures) = load_rules(repo_root, false, &files)?;
    let results: Vec<Result<bool, String>> = files
        .par_iter()
        .map(|path| verify_test_file_typecheck(path, repo_root, stdlib_dirs))
        .collect();
    let (total, rejected) = tally(&files, results, &mut failures);
    let known = baseline.settle(failures, false)?;
    Ok(SuiteStats {
        total,
        rejected,
        executed: 0,
        tools: 0,
        known,
    })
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
    if fm.expect.as_deref() == Some("tool") {
        // A tool case runs as its command says, in a full run alone.
        return Ok(());
    }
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
            && !d.text.contains(exp_msg)
            && !d.related.iter().any(|r| r.message.contains(exp_msg))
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
) -> Result<SuiteStats, Vec<String>> {
    let mut files = Vec::new();
    collect_honk_files(&repo_root.join("tests"), &mut files);
    collect_honk_files(&repo_root.join("stdlib"), &mut files);
    files.sort();
    let (baseline, mut failures) = load_rules(repo_root, false, &files)?;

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

            verify_source_parse(path, &src, repo_root, stdlib_dirs).map(|()| is_parse_reject)
        })
        .collect();

    let (total, rejected) = tally(&files, results, &mut failures);
    let known = baseline.settle(failures, false)?;
    Ok(SuiteStats {
        total,
        rejected,
        executed: 0,
        tools: 0,
        known,
    })
}
