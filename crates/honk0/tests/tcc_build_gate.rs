//! Gate: `honk0 build` (the embedded tcc) and `honk0 build --release` (the
//! host C compiler) give executables that behave alike on suite programs,
//! threads and floating-point formatting included.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn build_and_run(root: &Path, case: &str, exe: &Path, release: bool) -> (i32, Vec<u8>) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_honk0"));
    cmd.arg("build");
    if release {
        cmd.arg("--release");
    }
    let out = cmd
        .arg("-o")
        .arg(exe)
        .arg(case)
        .current_dir(root)
        .output()
        .expect("run honk0 build");
    assert!(
        out.status.success(),
        "honk0 build{} {case} failed:\n{}",
        if release { " --release" } else { "" },
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(exe).output().expect("run the built program");
    (run.status.code().unwrap_or(-1), run.stdout)
}

#[test]
fn tcc_and_release_builds_agree() {
    let root = repo_root();
    let dir = root.join("target").join("tcc-build-gate");
    std::fs::create_dir_all(&dir).expect("create gate dir");
    for (k, case) in [
        "tests/threads/codegen_threads.honk",
        "tests/stdlib/parse_flt_reference.honk",
        "tests/stdlib/stdlib_base64.honk",
    ]
    .iter()
    .enumerate()
    {
        let fast = build_and_run(&root, case, &dir.join(format!("p{k}_tcc")), false);
        let slow = build_and_run(&root, case, &dir.join(format!("p{k}_cc")), true);
        assert!(!fast.1.is_empty(), "{case}: the tcc build printed nothing");
        assert_eq!(fast, slow, "{case}: tcc and --release builds differ");
    }
}
