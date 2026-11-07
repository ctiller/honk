//! Known failures (testing.md "Baselines"): `tests/baseline/honk0.txt` lists
//! suite roots whose failure is tolerated, and in a full run requires that a
//! listed root still fails.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const BASELINE_FILE: &str = "tests/baseline/honk0.txt";

/// A failure attributed to the suite root it belongs to.
#[derive(Clone, Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub message: String,
    /// A fatal failure is never tolerated, even for a listed root.
    pub fatal: bool,
}

impl Failure {
    pub fn new(path: &Path, message: String) -> Failure {
        Failure {
            path: path.to_path_buf(),
            message,
            fatal: false,
        }
    }

    pub fn fatal(path: &Path, message: String) -> Failure {
        Failure {
            fatal: true,
            ..Failure::new(path, message)
        }
    }
}

/// What a suite run verified.
#[derive(Debug, Default, Clone, Copy)]
pub struct SuiteStats {
    pub total: usize,
    pub rejected: usize,
    pub executed: usize,
    /// Tool cases run (testing.md), those honk0 skips left out.
    pub tools: usize,
    pub known: usize,
}

impl SuiteStats {
    /// `N known failures, P% passing` for the summary line.
    pub fn tail(&self) -> String {
        let pass = self.total.saturating_sub(self.known) as f64 * 100.0 / self.total.max(1) as f64;
        let s = if self.known == 1 { "" } else { "s" };
        format!("{} known failure{s}, {pass:.1}% passing", self.known)
    }
}

/// The repository-relative, `/`-separated form of a path under `root`.
pub fn rel_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

pub struct Baseline {
    root: PathBuf,
    /// Entries that apply to this run.
    applicable: HashSet<String>,
    /// Every listed path, applicable or not.
    listed: HashSet<String>,
}

impl Baseline {
    /// Reads and validates the baseline against the suite roots `files`.
    pub fn load(root: &Path, native: bool, files: &[PathBuf]) -> Result<Baseline, Vec<String>> {
        let text = std::fs::read_to_string(root.join(BASELINE_FILE)).unwrap_or_default();
        let roots: HashSet<String> = files.iter().map(|f| rel_path(root, f)).collect();
        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        let mut applicable = HashSet::new();
        let mut listed = HashSet::new();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = format!("{BASELINE_FILE}:{}", n + 1);
            let (is_native, path) = match line.strip_prefix("native:") {
                Some(rest) => match rest.strip_prefix(' ') {
                    Some(p) => (true, p.trim()),
                    None => {
                        errors.push(format!("{at}: malformed entry `{line}`"));
                        continue;
                    }
                },
                None => (false, line),
            };
            if path.is_empty() || path.contains(char::is_whitespace) || path.contains(':') {
                errors.push(format!("{at}: malformed entry `{line}`"));
                continue;
            }
            if !roots.contains(path) {
                errors.push(format!("{at}: `{path}` is not a suite root that exists"));
                continue;
            }
            if !seen.insert((is_native, path.to_string())) {
                errors.push(format!("{at}: duplicate entry `{line}`"));
                continue;
            }
            listed.insert(path.to_string());
            if !is_native || native {
                applicable.insert(path.to_string());
            }
        }
        if errors.is_empty() {
            Ok(Baseline {
                root: root.to_path_buf(),
                applicable,
                listed,
            })
        } else {
            Err(errors)
        }
    }

    /// Whether `rel` is listed at all (plain or `native:`).
    pub fn is_listed(&self, rel: &str) -> bool {
        self.listed.contains(rel)
    }

    pub fn has_unlisted(&self, failures: &[Failure]) -> bool {
        failures
            .iter()
            .any(|f| f.fatal || !self.applicable.contains(&rel_path(&self.root, &f.path)))
    }

    /// Reports known failures and returns their number, or the failure lines
    /// that fail the run. `full` adds the ratchet.
    pub fn settle(&self, failures: Vec<Failure>, full: bool) -> Result<usize, Vec<String>> {
        let mut errors = Vec::new();
        let mut failed = HashSet::new();
        let mut known = 0;
        for f in failures {
            let rel = rel_path(&self.root, &f.path);
            if f.fatal || !self.applicable.contains(&rel) {
                errors.push(f.message);
                continue;
            }
            let first = f.message.lines().next().unwrap_or("");
            let shown = f.path.display().to_string();
            let detail = first.strip_prefix(&shown).unwrap_or(first);
            let detail = detail.strip_prefix(": ").unwrap_or(detail);
            eprintln!("KNOWN: {rel}: {detail}");
            if failed.insert(rel) {
                known += 1; // a case, however many of its jobs failed
            }
        }
        if full {
            let mut stale: Vec<&String> = self
                .applicable
                .iter()
                .filter(|p| !failed.contains(*p))
                .collect();
            stale.sort();
            for p in stale {
                errors.push(format!(
                    "{p}: listed in {BASELINE_FILE} but passes; remove the entry"
                ));
            }
        }
        if errors.is_empty() {
            Ok(known)
        } else {
            Err(errors)
        }
    }
}
