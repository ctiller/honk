//! Gate: every positive acceptance program, compiled through emitted C99 and
//! the native toolchain under the repository's strict flags, matches its oracle;
//! and the standalone `.c` form of a sample compiles under the same flags at -O1.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn native_suite_passes_under_strict_c_flags() {
    let root = repo_root();
    let out = Command::new(env!("CARGO_BIN_EXE_honk0"))
        .args(["test", "--native"])
        .current_dir(&root)
        .output()
        .expect("run honk0 test --native");
    assert!(
        out.status.success(),
        "honk0 test --native failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(not(windows))]
#[test]
fn standalone_c_compiles_under_strict_flags() {
    let root = repo_root();
    let dir = root.join("target").join("native-c-gate");
    std::fs::create_dir_all(&dir).expect("create gate dir");
    let cc = std::env::var("HONK_CC").unwrap_or_else(|_| "cc".into());
    for (k, case) in [
        // Copies, in the language honk0 compiles today, of suite cases since
        // written to forms it does not implement yet.
        "crates/honk0/tests/fixtures/assert_statement_fails.honk",
        "crates/honk0/tests/fixtures/queue_bounds.honk",
        "crates/honk0/tests/fixtures/stdlib_regex.honk",
        "crates/honk0/tests/fixtures/stdlib_json.honk",
        "tests/tools/build_runtime_extern.honk",
        "tests/codegen/unused_slice_parameters.honk",
        "tests/tools/build_payloadless_variant_copies.honk",
    ]
    .iter()
    .enumerate()
    {
        let c_path = dir.join(format!("standalone_{k}.c"));
        let built = Command::new(env!("CARGO_BIN_EXE_honk0"))
            .arg("build")
            .arg(root.join(case))
            .arg("-o")
            .arg(&c_path)
            .current_dir(&root)
            .output()
            .expect("run honk0 build");
        assert!(built.status.success(), "{case}: honk0 build -o .c failed");
        let cc_out = Command::new(&cc)
            .args(honk0::toolchain::CC_STRICT)
            // Optimized, as native builds are: some warnings (maybe-uninitialized)
            // need the optimizer's data flow.
            .arg("-O1")
            .arg("-c")
            .arg(&c_path)
            .arg("-o")
            .arg(dir.join(format!("standalone_{k}.o")))
            .output()
            .expect("run C compiler");
        assert!(
            cc_out.status.success(),
            "{case}: standalone C fails strict flags:\n{}",
            String::from_utf8_lossy(&cc_out.stderr)
        );
    }
}
