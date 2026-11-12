//! Gate: the runner honours `tests/baseline/honk0.txt` and checks rejection
//! counterparts (testing.md "Baselines"), exercised on a tiny synthetic root.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SPEC: &str = "spec: [\"docs/design/03-effects-and-lowering.md#3.1\"]";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir").flatten() {
        let dest = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            std::fs::copy(entry.path(), &dest).expect("copy file");
        }
    }
}

/// A scratch root with the repository's docs and stdlib, and no cases.
struct Root(PathBuf);

impl Root {
    fn new(name: &str) -> Root {
        let dir = repo_root()
            .join("target")
            .join("baseline-gate")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy_dir(&repo_root().join("docs"), &dir.join("docs"));
        copy_dir(&repo_root().join("stdlib"), &dir.join("stdlib"));
        Root(dir)
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        std::fs::write(path, text).expect("write file");
    }

    fn ok_case(&self, rel: &str) {
        self.write(
            rel,
            &format!("---\n{SPEC}\nexpect: \"ok\"\n---\nfn main() {{ }}\n"),
        );
    }

    /// An `expect: "ok"` case that does not typecheck.
    fn broken_case(&self, rel: &str) {
        self.write(
            rel,
            &format!("---\n{SPEC}\nexpect: \"ok\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"),
        );
    }

    fn reject_case(&self, rel: &str, counterpart: &str) {
        self.write(
            rel,
            &format!(
                "---\n{SPEC}\nexpect: \"reject\"\ncounterpart: \"{counterpart}\"\nphase: \"typecheck\"\nmessage: \"\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"
            ),
        );
    }

    fn baseline(&self, text: &str) {
        self.write("tests/baseline/honk0.txt", text);
    }

    fn run(&self, flags: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_honk0"))
            .arg("test")
            .args(flags)
            .arg("--root")
            .arg(&self.0)
            .arg("--stdlib")
            .arg(self.0.join("stdlib"))
            .output()
            .expect("run honk0 test")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn listed_failure_is_tolerated_and_unlisted_fails() {
    let root = Root::new("tolerate");
    root.ok_case("tests/good.honk");
    root.broken_case("tests/bad.honk");

    let out = root.run(&[]);
    assert!(!out.status.success(), "unlisted failure must fail");
    assert!(stderr(&out).contains("FAIL: "), "{}", stderr(&out));

    root.baseline("# known\n\ntests/bad.honk\n");
    let out = root.run(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("KNOWN: tests/bad.honk: "),
        "{}",
        stderr(&out)
    );
    assert!(
        stdout(&out).contains("1 known failure, "),
        "{}",
        stdout(&out)
    );
}

#[test]
fn listed_case_that_passes_fails_a_full_run_only() {
    let root = Root::new("ratchet");
    root.ok_case("tests/good.honk");
    root.baseline("tests/good.honk\n");

    let out = root.run(&[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains(
            "FAIL: tests/good.honk: listed in tests/baseline/honk0.txt but passes; remove the entry"
        ),
        "{}",
        stderr(&out)
    );
    let out = root.run(&["--typecheck"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let out = root.run(&["--parse"]);
    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn bad_entries_fail_every_mode() {
    let root = Root::new("entries");
    root.ok_case("tests/good.honk");
    for (text, want) in [
        ("tests/missing.honk\n", "is not a suite root that exists"),
        ("tests/good.honk\ntests/good.honk\n", "duplicate entry"),
        ("native:tests/good.honk\n", "malformed entry"),
        ("tests/good.honk extra\n", "malformed entry"),
    ] {
        root.baseline(text);
        for flags in [&[][..], &["--typecheck"], &["--parse"], &["--native"]] {
            let out = root.run(flags);
            assert!(!out.status.success(), "{text:?} {flags:?}");
            assert!(stderr(&out).contains(want), "{text:?}: {}", stderr(&out));
        }
    }
}

#[test]
fn native_entries_apply_only_to_native_runs() {
    let root = Root::new("native");
    root.ok_case("tests/good.honk");
    root.baseline("native: tests/good.honk\n");

    let out = root.run(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let out = root.run(&["--native"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("tests/good.honk: listed in tests/baseline/honk0.txt but passes"),
        "{}",
        stderr(&out)
    );

    root.broken_case("tests/good.honk");
    let out = root.run(&["--native"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("KNOWN: tests/good.honk: "));
    let out = root.run(&[]);
    assert!(!out.status.success(), "the JIT run ignores native: entries");
}

#[test]
fn counterparts_must_be_compiling_suite_roots() {
    let root = Root::new("counterpart");
    root.ok_case("tests/good.honk");
    root.reject_case("tests/rejects.honk", "tests/good.honk");
    let out = root.run(&[]);
    assert!(out.status.success(), "{}", stderr(&out));

    root.reject_case("tests/rejects.honk", "tests/nowhere.honk");
    for flags in [&[][..], &["--typecheck"], &["--parse"]] {
        let out = root.run(flags);
        assert!(!out.status.success(), "{flags:?}");
        assert!(
            stderr(&out).contains("counterpart `tests/nowhere.honk` is not an existing suite root"),
            "{}",
            stderr(&out)
        );
    }

    root.reject_case("tests/rejects.honk", "tests/other_reject.honk");
    root.reject_case("tests/other_reject.honk", "tests/good.honk");
    let out = root.run(&["--typecheck"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("must have `expect: \"ok\"`"));

    // A baselined counterpart is a known failure of its own; the rejection
    // case still stands on its diagnostic.
    root.reject_case("tests/rejects.honk", "tests/good.honk");
    root.baseline("tests/good.honk\n");
    root.broken_case("tests/good.honk");
    let out = root.run(&["--typecheck"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("KNOWN: tests/good.honk"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn listed_front_end_failure_does_not_skip_execution() {
    let root = Root::new("both");
    root.ok_case("tests/good.honk");
    root.ok_case("tests/counterpart.honk");
    // A rejection test that does not reject: a front-end failure.
    root.write(
        "tests/no_reject.honk",
        &format!("---\n{SPEC}\nexpect: \"reject\"\ncounterpart: \"tests/counterpart.honk\"\nphase: \"typecheck\"\nmessage: \"x\"\n---\nfn main() {{ }}\n"),
    );
    // A program whose exit code differs from its oracle: a runtime failure.
    root.write(
        "tests/wrong_exit.honk",
        &format!("---\n{SPEC}\nexpect: \"ok\"\nexit: 3\n---\nfn main() {{ }}\n"),
    );
    root.baseline("tests/no_reject.honk\ntests/wrong_exit.honk\n");

    let out = root.run(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("KNOWN: tests/no_reject.honk: "));
    assert!(stderr(&out).contains("KNOWN: tests/wrong_exit.honk: "));
    assert!(
        stdout(&out).contains("2 known failures"),
        "{}",
        stdout(&out)
    );
}

/// Every negative oracle (testing.md: `wrong_stdout`, `wrong_stderr`,
/// `wrong_exit`) fails a run whose output it matches, and only then.
#[test]
fn negative_oracles_fail_only_on_a_match() {
    let program = "import os;\nfn main() { print(\"out\"); abort(\"boom\"); }\n";
    let case = |extra: &str| {
        format!(
            "---\n{SPEC}\nexpect: \"ok\"\nexit: 70\nstdout: \"out\\n\"\nstderr: \"honk runtime error: boom\"\n{extra}\n---\n{program}"
        )
    };
    for (oracle, matching, missing) in [
        ("wrong_stdout", "\"out\\n\"", "\"other\\n\""),
        ("wrong_stderr", "\"runtime error: boom (\"", "\"boom!\""),
        ("wrong_exit", "70", "0"),
    ] {
        let root = Root::new(&format!("neg-{oracle}"));
        root.write("tests/n.honk", &case(&format!("{oracle}: {missing}")));
        let out = root.run(&[]);
        assert!(
            out.status.success(),
            "{oracle} not matching: {}",
            stderr(&out)
        );
        root.write("tests/n.honk", &case(&format!("{oracle}: {matching}")));
        let out = root.run(&[]);
        assert!(!out.status.success(), "{oracle} matching must fail");
        assert!(
            stderr(&out).contains(&format!("matched negative oracle {oracle}")),
            "{oracle}: {}",
            stderr(&out)
        );
    }
}

/// A baseline excuses a case's outcome, never its own form (testing.md): a
/// listed case with an unresolved spec link or a missing counterpart still
/// fails every mode.
#[test]
fn listing_does_not_excuse_a_cases_form() {
    let head = format!("---\n{SPEC}\n");
    let cases = [
        (
            "badlink",
            "---\nspec: [\"docs/design/nowhere.md#1\"]\nexpect: \"ok\"\n---\nfn main() { }\n"
                .to_string(),
        ),
        ("orphan", String::new()),
        (
            "nophase",
            format!("{head}expect: \"reject\"\ncounterpart: \"tests/good.honk\"\nmessage: \"\"\n---\nfn main() {{ }}\n"),
        ),
        (
            "spacedorphan",
            format!("{head}expect: \"reject\"\ncounterpart : \"tests/nowhere.honk\"\nphase: \"typecheck\"\nmessage: \"\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"),
        ),
        (
            "specstring",
            "---\nspec: \"docs/design/03-effects-and-lowering.md#3.1\"\nexpect: \"ok\"\n---\nfn main() { }\n".to_string(),
        ),
        (
            "numline",
            format!("{head}expect: \"reject\"\ncounterpart: \"tests/good.honk\"\nphase: \"typecheck\"\nline: \"5\"\nmessage: \"\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"),
        ),
        ("badexpect", format!("{head}expect: \"maybe\"\n---\nfn main() {{ }}\n")),
        ("noexpect", format!("{head}---\nfn main() {{ }}\n")),
        ("nofrontmatter", "fn main() { }\n".to_string()),
        (
            "dotdot",
            "---\nspec: [\"docs/design/../rules/review.md#Review\"]\nexpect: \"ok\"\n---\nfn main() { }\n".to_string(),
        ),
        (
            "wordline",
            format!("{head}expect: \"reject\"\ncounterpart: \"tests/good.honk\"\nphase: \"typecheck\"\nline: \"abc\"\nmessage: \"\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"),
        ),
        (
            "badfm",
            format!("{head}expect: \"ok\"\ntimeout: @\n---\nfn main() {{ }}\n"),
        ),
        (
            "emptywrong",
            format!("{head}expect: \"ok\"\nwrong_stderr: \"\"\n---\nfn main() {{ }}\n"),
        ),
        (
            "unknownkey",
            format!("{head}expect: \"ok\"\nstdot: \"x\"\n---\nfn main() {{ }}\n"),
        ),
        (
            "mistyped",
            format!("{head}expect: \"ok\"\nexit: \"0\"\n---\nfn main() {{ }}\n"),
        ),
        (
            "nocounterpart",
            format!(
                "{head}expect: \"reject\"\nphase: \"typecheck\"\nmessage: \"\"\n---\nfn main() {{ let x: i32 = \"s\"; }}\n"
            ),
        ),
    ];
    // Independent roots: check them in parallel to keep the gate fast.
    std::thread::scope(|scope| {
        for (name, text) in &cases {
            scope.spawn(move || {
                let root = Root::new(&format!("form-{name}"));
                root.ok_case("tests/good.honk");
                let rel = format!("tests/{name}.honk");
                if *name == "orphan" {
                    root.reject_case(&rel, "tests/nowhere.honk");
                } else {
                    root.write(&rel, text);
                }
                root.baseline(&format!("{rel}\n"));
                for flags in [&[][..], &["--typecheck"], &["--parse"]] {
                    let out = root.run(flags);
                    let err = stderr(&out);
                    assert!(!out.status.success(), "{name} {flags:?}: {err}");
                    let failed = err
                        .lines()
                        .any(|l| l.starts_with("FAIL: ") && l.replace('\\', "/").contains(&rel));
                    assert!(failed, "{name} {flags:?}: {err}");
                }
            });
        }
    });
}

/// Known failures count cases: a listed `// dump-runtime` case runs twice and
/// fails twice, but is one known failure.
#[test]
fn known_failures_count_cases() {
    let root = Root::new("count");
    root.ok_case("tests/good.honk");
    root.write(
        "tests/twice.honk",
        &format!("---\n{SPEC}\nexpect: \"ok\"\nstdout: \"never\"\n---\n// dump-runtime\nimport os;\nfn main() {{ print(\"x\"); }}\n"),
    );
    root.baseline("tests/twice.honk\n");
    let out = root.run(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stderr(&out).matches("KNOWN: tests/twice.honk").count(),
        2,
        "{}",
        stderr(&out)
    );
    assert!(
        stdout(&out).contains(", 1 known failure, "),
        "{}",
        stdout(&out)
    );
}

/// Each run gives its programs a fresh working directory of their own
/// (testing.md): a case that fails if its scratch file is already there
/// passes on every run, though it never removes the file.
#[test]
fn programs_run_in_a_fresh_directory() {
    let root = Root::new("fresh-cwd");
    root.write(
        "tests/scratch.honk",
        &format!(
            "---\n{SPEC}\nexpect: \"ok\"\nstdout: \"true\\n\"\nwrong_stdout: \"leftover\\n\"\n---\nimport os;\nprogram main(args: const u8[:][:]) / {{ Fs, Stdio, Foreign }} {{ if Fs::file_exists(\"left.txt\") {{ print(\"leftover\"); }} else {{ match Fs::write_file(\"left.txt\", \"x\") {{ Ok => print(\"true\"), Err => print(\"false\") }} }} }}\n"
        ),
    );
    for flags in [&[][..], &["--native"]] {
        for run in 0..2 {
            let out = root.run(flags);
            assert!(
                out.status.success(),
                "{flags:?} run {run}: {}",
                stderr(&out)
            );
        }
    }
    assert!(
        !root.0.join("left.txt").exists(),
        "a program wrote into the root"
    );
}

/// Under a relative --root, a JIT program still finds its resource_dir()
/// (the entry source's directory) though it runs elsewhere. honk0 cannot yet
/// bind the text payload of the result, so only success is observed.
#[test]
fn resource_dir_survives_a_relative_root() {
    let root = Root::new("resources");
    root.write("tests/a/data.txt", "hello");
    root.write(
        "tests/a/res.honk",
        &format!(
            "---\n{SPEC}\nexpect: \"ok\"\nstdout: \"true\\n\"\nwrong_stdout: \"false\\n\"\n---\nimport os;\nprogram main(args: const u8[:][:]) / {{ Env, Stdio, Foreign }} {{ match Env::resource_dir() {{ Ok => print(\"true\"), Err => print(\"false\") }} }}\n"
        ),
    );
    let out = Command::new(env!("CARGO_BIN_EXE_honk0"))
        .args(["test", "--root", "."])
        .arg("--stdlib")
        .arg(root.0.join("stdlib"))
        .current_dir(&root.0)
        .output()
        .expect("run honk0 test");
    assert!(out.status.success(), "{}", stderr(&out));
}
