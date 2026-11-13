//! Gate: the runtime's `gs_os_run_inherit`, with which `honkc run` runs its
//! program, gives the child this process's standard streams (tools §7.1):
//! the child reads standard input as it goes, its output arrives without
//! waiting for the end of input, and an input never closed does not hold
//! up a child that does not read it.

#![cfg(not(windows))]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn build_runner() -> PathBuf {
    let root = repo_root();
    let dir = root.join("target").join("run-inherit-gate");
    std::fs::create_dir_all(&dir).expect("create gate dir");
    let exe = dir.join(format!("run_inherit_{}", std::process::id()));
    let built = Command::new(env!("CARGO_BIN_EXE_honk0"))
        .arg("build")
        .arg(root.join("crates/honk0/tests/fixtures/run_inherit.honk"))
        .arg("-o")
        .arg(&exe)
        .current_dir(&root)
        .output()
        .expect("run honk0 build");
    assert!(
        built.status.success(),
        "honk0 build failed:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    exe
}

#[test]
fn child_shares_standard_streams() {
    let exe = build_runner();
    let mut child = Command::new(&exe)
        .args(["sh", "-c", "echo before; read l; echo \"got $l\"; exit 3"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start runner");
    let mut out = child.stdout.take().expect("stdout");
    // The child's first line arrives while standard input is still open.
    let mut first = [0u8; 7];
    out.read_exact(&mut first).expect("first line");
    assert_eq!(&first, b"before\n");
    let mut input = child.stdin.take().expect("stdin");
    input.write_all(b"hi\n").expect("write stdin");
    let mut rest = String::new();
    out.read_to_string(&mut rest).expect("rest");
    assert_eq!(rest, "got hi\n");
    assert_eq!(child.wait().expect("wait").code(), Some(3));
    drop(input);

    // Standard input left open: a child that never reads it still ends.
    let mut child = Command::new(&exe)
        .args(["sh", "-c", "echo done"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start runner");
    let held = child.stdin.take();
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().expect("try_wait") {
            break Some(s);
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(held);
    let mut text = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut text)
        .expect("read");
    assert!(
        status.is_some_and(|s| s.success()),
        "runner waited on stdin"
    );
    assert_eq!(text, "done\n");
    let _ = std::fs::remove_file(&exe);
}
