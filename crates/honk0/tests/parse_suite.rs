use std::path::{Path, PathBuf};

use honk0::loader::stdlib_dirs;
use honk0::runner::{run_parse_suite, verify_source_parse};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn verify_entire_parse_suite_and_stdlib() {
    let root = repo_root();
    let dirs = stdlib_dirs(Some(root.join("stdlib").to_str().unwrap()), None);
    let stats = run_parse_suite(&root, &dirs)
        .unwrap_or_else(|errs| panic!("parse suite failed:\n{}", errs.join("\n")));
    let (files, parse_rejects) = count_honk_files(&root);
    assert_eq!(
        stats.total, files,
        "the parse suite must visit every .honk file"
    );
    assert_eq!(
        stats.rejected, parse_rejects,
        "every phase: \"parse\" rejection test must be matched"
    );
}

/// The `.honk` files under `tests/` and `stdlib/`, and how many of them are
/// parse-phase rejection tests, counted independently of the runner.
fn count_honk_files(root: &Path) -> (usize, usize) {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "honk") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&root.join("tests"), &mut files);
    walk(&root.join("stdlib"), &mut files);
    let rejects = files
        .iter()
        .filter(|p| {
            let src = std::fs::read_to_string(p).unwrap_or_default();
            src.contains("expect: \"reject\"") && src.contains("phase: \"parse\"")
        })
        .count();
    (files.len(), rejects)
}

#[test]
fn falsify_parse_verifier_controls() {
    let root = repo_root();
    let dirs = stdlib_dirs(Some(root.join("stdlib").to_str().unwrap()), None);
    let dummy_path = root.join("tests/syntax/synthetic.honk");

    let valid_ok = "---\nspec: [\"docs/design/language/02-lexical-elements.md#2\"]\nexpect: \"ok\"\nwrong_stdout: \"bad\"\n---\nfn main() {\n    let x = 1;\n}\n";
    assert!(verify_source_parse(&dummy_path, valid_ok, &root, &dirs).is_ok());

    let broken_ok = "---\nspec: [\"docs/design/language/02-lexical-elements.md#2\"]\nexpect: \"ok\"\nwrong_stdout: \"bad\"\n---\nfn main() {\n    let x = ;\n}\n";
    assert!(
        verify_source_parse(&dummy_path, broken_ok, &root, &dirs).is_err(),
        "must reject syntax error in expect: \"ok\" test"
    );

    let valid_reject = "---\nspec: [\"docs/design/language/07.8-recursion.md#7.8\"]\nexpect: \"reject\"\ncounterpart: \"tests/codegen/cycle_static_stacks.honk\"\nphase: \"parse\"\nline: 10\ncolumn: 10\nmessage: \"type alias cycle involving: B\"\n---\ntype A = B;\ntype B = A;\nfn main() { }\n";
    assert!(verify_source_parse(&dummy_path, valid_reject, &root, &dirs).is_ok());

    let wrong_line = valid_reject.replace("line: 10", "line: 11");
    assert!(
        verify_source_parse(&dummy_path, &wrong_line, &root, &dirs).is_err(),
        "must reject wrong line number"
    );

    let wrong_col = valid_reject.replace("column: 10", "column: 9");
    assert!(
        verify_source_parse(&dummy_path, &wrong_col, &root, &dirs).is_err(),
        "must reject wrong column number"
    );

    let wrong_msg = valid_reject.replace(
        "type alias cycle involving: B",
        "completely different error",
    );
    assert!(
        verify_source_parse(&dummy_path, &wrong_msg, &root, &dirs).is_err(),
        "must reject wrong diagnostic message"
    );

    let unrejected = valid_reject.replace("type B = A;", "type B = i64;");
    assert!(
        verify_source_parse(&dummy_path, &unrejected, &root, &dirs).is_err(),
        "must reject phase: \"parse\" test that parses cleanly"
    );
}
