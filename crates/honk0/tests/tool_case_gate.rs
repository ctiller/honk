//! Gate: tool cases (testing.md, "Tool cases") on a tiny synthetic root:
//! their form is checked in every mode, a case outside tools §7.6's subset
//! is skipped, and a wrong oracle fails the run.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SPEC: &str = "spec: [\"docs/design/07.3-exit-status.md#7.3\"]";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

/// A scratch root holding the repository's docs (for spec links) and the
/// given cases.
struct Root(PathBuf);

impl Root {
    fn new(name: &str, cases: &[(&str, String)]) -> Root {
        let dir = repo_root()
            .join("target")
            .join("tool-case-gate")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let docs = dir.join("docs").join("design");
        std::fs::create_dir_all(&docs).expect("create docs");
        let spec = repo_root().join("docs/design/07.3-exit-status.md");
        std::fs::copy(spec, docs.join("07.3-exit-status.md")).expect("copy spec");
        for (rel, text) in cases {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
            std::fs::write(path, text).expect("write case");
        }
        Root(dir)
    }

    fn run(&self, flags: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_honk0"))
            .arg("test")
            .args(flags)
            .arg("--root")
            .arg(&self.0)
            .arg("--stdlib")
            .arg(repo_root().join("stdlib"))
            .output()
            .expect("run honk0 test")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tool(keys: &str) -> String {
    format!("---\n{SPEC}\nexpect: \"tool\"\n{keys}\n---\n")
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn malformed_tool_cases_fail_every_mode() {
    let bad = [
        (
            "tests/ok_with_command.honk",
            format!("---\n{SPEC}\nexpect: \"ok\"\ncommand: [\"check\"]\n---\nfn main() {{ }}\n"),
            "key command is only for a tool case",
        ),
        (
            "tests/tools/no_command.honk",
            tool("exit: 0\nwrong_exit: 1"),
            "a tool case needs a command",
        ),
        (
            "tests/tools/no_wrong_exit.honk",
            tool("command: [\"--version\"]"),
            "needs wrong_exit",
        ),
        (
            "tests/tools/no_wrong_writes.honk",
            tool("command: [\"--version\"]\nwrong_exit: 2\nwrites: []"),
            "needs wrong_writes",
        ),
        (
            "tests/elsewhere.honk",
            tool("command: [\"--version\"]\nwrong_exit: 2"),
            "a tool case lives under tests/tools/",
        ),
    ];
    for (rel, case, want) in bad {
        let root = Root::new("form", &[(rel, case)]);
        for flags in [&[][..], &["--parse"], &["--typecheck"]] {
            let out = root.run(flags);
            assert!(!out.status.success(), "{rel} {flags:?}");
            assert!(
                text(&out.stderr).contains(want),
                "{rel}: {}",
                text(&out.stderr)
            );
        }
    }
}

#[test]
fn tool_cases_run_skip_and_fail() {
    let pass = tool("command: [\"--version\"]\nwrong_exit: 2");
    let skipped = tool("command: [\"obligations\", \"{case}\"]\nwrong_exit: 2");
    let root = Root::new(
        "run",
        &[
            ("tests/tools/pass.honk", pass),
            ("tests/tools/skipped.honk", skipped),
        ],
    );
    let out = root.run(&[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        text(&out.stdout).contains("1 tool cases run"),
        "{}",
        text(&out.stdout)
    );

    let wrong = tool("command: [\"--version\"]\nexit: 2\nwrong_exit: 0");
    let root = Root::new("wrong", &[("tests/tools/wrong.honk", wrong)]);
    let out = root.run(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("expected status 2"),
        "{}",
        text(&out.stderr)
    );
    // Failures on standard error, the summary line on standard output.
    assert!(
        text(&out.stdout).contains("1 failure(s)"),
        "{}",
        text(&out.stdout)
    );
}
