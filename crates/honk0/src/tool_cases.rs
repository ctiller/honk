//! Tool cases (testing.md, "Tool cases"): a case under `tests/tools/` runs
//! its `command` with this compiler in a fresh working directory holding
//! the case and its `files`, and the run compares its standard output and
//! error, its status, and the files it wrote with the case's oracles and
//! their `wrong_` controls. Cases outside tools §7.6's subset are skipped.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::baseline::Failure;
use crate::frontmatter::{Frontmatter, split_frontmatter};

/// honkc's commands and options that tools §7.6 leaves out of honk0's.
const OUTSIDE_SUBSET: &[&str] = &["obligations", "generate-fuzzers", "lsp", "--message-format"];

/// Whether honk0 runs a case with this command line: the words before a
/// `--` (after it come a program's arguments) name nothing outside its
/// subset (tools §7.6).
pub fn in_subset(command: &[String]) -> bool {
    command.iter().take_while(|w| *w != "--").all(|w| {
        let word = w.split_once('=').map_or(w.as_str(), |(k, _)| k);
        !OUTSIDE_SUBSET.contains(&word)
    })
}

/// The files under `dir`, by their `/`-separated paths relative to it.
fn files_under(dir: &Path) -> BTreeSet<String> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.insert(crate::baseline::rel_path(base, &p));
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out
}

struct Outcome {
    status: i32,
    stdout: String,
    stderr: String,
    writes: BTreeSet<String>,
}

fn file_name(p: &Path) -> Result<String, String> {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{} names no file", p.display()))
}

/// Runs the case's command in a fresh directory of its own.
fn run(path: &Path, root: &Path, fm: &Frontmatter, command: &[String]) -> Result<Outcome, String> {
    let scratch = crate::toolchain::scratch_dir("tool")?;
    let dir = scratch.path();
    let case = file_name(path)?;
    let copy = |from: &Path, name: &str| {
        std::fs::copy(from, dir.join(name))
            .map(|_| ())
            .map_err(|e| format!("cannot copy {}: {e}", from.display()))
    };
    copy(path, &case)?;
    for f in fm.files.iter().flatten() {
        let from = root.join(f);
        copy(&from, &file_name(&from)?)?;
    }
    let before = files_under(dir);
    let exe = std::env::current_exe().map_err(|e| format!("cannot find honk0 itself: {e}"))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(command.iter().map(|w| w.replace("{case}", &case)))
        .current_dir(dir)
        .env("HONK_STDLIB", root.join("stdlib"));
    let input = fm.stdin.as_deref().unwrap_or("").as_bytes();
    let label = path.display().to_string();
    let (status, out, err) =
        crate::jit::run_command_with_input(&mut cmd, &label, fm.timeout_duration(), input)?;
    let writes = files_under(dir).difference(&before).cloned().collect();
    Ok(Outcome {
        status,
        stdout: String::from_utf8_lossy(&out).into_owned(),
        stderr: String::from_utf8_lossy(&err).into_owned(),
        writes,
    })
}

/// Whether every non-empty line of `want` is somewhere in `got`.
fn has_lines(got: &str, want: &str) -> Option<bool> {
    let mut lines = want
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .peekable();
    lines.peek()?;
    Some(lines.all(|l| got.contains(l)))
}

/// Whether every non-empty line of `wrong` is in a line of `got` that does
/// not begin with whitespace, tools §7.2's contract lines (testing.md).
pub(crate) fn wrong_lines_match(got: &str, wrong: &str) -> Option<bool> {
    let contract: Vec<&str> = got
        .lines()
        .filter(|l| !l.starts_with(char::is_whitespace))
        .collect();
    let mut lines = wrong
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .peekable();
    lines.peek()?;
    Some(lines.all(|l| contract.iter().any(|c| c.contains(l))))
}

fn set_of(list: &[String]) -> BTreeSet<String> {
    list.iter().cloned().collect()
}

/// The comparisons of testing.md, each with its `wrong_` control.
fn compare(fm: &Frontmatter, o: &Outcome) -> Result<(), String> {
    let got = format!(
        "\n--- status {}\n--- stdout:\n{}\n--- stderr:\n{}\n--- writes: {:?}",
        o.status, o.stdout, o.stderr, o.writes
    );
    let fail = |what: &str| Err(format!("{what}{got}"));
    // `{tool}` stands for the compiler's name in the text oracles.
    let tool = |s: &Option<String>| s.as_ref().map(|t| t.replace("{tool}", "honk0"));
    if let Some(want) = tool(&fm.stdout)
        && o.stdout != want
    {
        return fail(&format!("stdout is not {want:?}"));
    }
    if tool(&fm.wrong_stdout) == Some(o.stdout.clone()) {
        return fail("stdout matched wrong_stdout");
    }
    if let Some(want) = tool(&fm.stderr)
        && has_lines(&o.stderr, &want) == Some(false)
    {
        return fail("stderr is missing a line of stderr");
    }
    if let Some(wrong) = tool(&fm.wrong_stderr)
        && wrong_lines_match(&o.stderr, &wrong) == Some(true)
    {
        return fail("stderr matched wrong_stderr");
    }
    let want_exit = fm.exit.unwrap_or(0);
    if i64::from(o.status) != want_exit {
        return fail(&format!("expected status {want_exit}"));
    }
    if fm.wrong_exit == Some(i64::from(o.status)) {
        return fail("status matched wrong_exit");
    }
    if let Some(want) = &fm.writes
        && o.writes != set_of(want)
    {
        return fail(&format!("writes are not {want:?}"));
    }
    if let Some(wrong) = &fm.wrong_writes
        && o.writes == set_of(wrong)
    {
        return fail("writes matched wrong_writes");
    }
    Ok(())
}

/// Runs one case: Ok(false) when it is skipped (§7.6).
fn run_case(path: &Path, root: &Path) -> Result<bool, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fm = split_frontmatter(&src).map_err(|e| format!("{}: {e}", path.display()))?;
    let Some(command) = fm.command.as_deref() else {
        return Ok(false);
    };
    if !in_subset(command) {
        return Ok(false);
    }
    let o = run(path, root, &fm, command).map_err(|e| format!("{}: {e}", path.display()))?;
    compare(&fm, &o).map_err(|e| format!("{}: tool case: {e}", path.display()))?;
    Ok(true)
}

fn is_tool_case(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| split_frontmatter(&s).ok())
        .is_some_and(|fm| fm.expect.as_deref() == Some("tool"))
}

/// Runs the suite's tool cases: how many ran, and their failures. The
/// cases' form (keys, controls) is checked with every case's (spec_links).
pub fn run_tool_cases(root: &Path, files: &[PathBuf]) -> (usize, Vec<Failure>) {
    let cases: Vec<&PathBuf> = files.iter().filter(|p| is_tool_case(p)).collect();
    let results: Vec<(&PathBuf, Result<bool, String>)> =
        cases.par_iter().map(|p| (*p, run_case(p, root))).collect();
    let mut ran = 0;
    let mut failures = Vec::new();
    for (p, r) in results {
        match r {
            Ok(true) => ran += 1,
            Ok(false) => {}
            Err(e) => failures.push(Failure::new(p, e)),
        }
    }
    (ran, failures)
}
