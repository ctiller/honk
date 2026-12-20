use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn run_honkfmt(args: &[&str], stdin_bytes: Option<&[u8]>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_honk0"));
    cmd.args(["run", "honkfmt/main.honk", "--"])
        .args(args)
        .current_dir(repo_root())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_bytes.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().expect("spawn honkfmt");
    if let Some(bytes) = stdin_bytes {
        child
            .stdin
            .take()
            .expect("stdin pipe")
            .write_all(bytes)
            .expect("write stdin");
    }
    child.wait_with_output().expect("wait honkfmt")
}

#[test]
fn honkfmt_check_stdin_noncanonical_and_canonical() {
    let non_canon = b"fn f(x:i64)->i64{return x;}\n";
    let out = run_honkfmt(&["--check"], Some(non_canon));
    assert_eq!(
        out.status.code(),
        Some(1),
        "expected exit 1 on non-canonical stdin; stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        "<stdin>\n"
    );

    let canon = b"fn f(x: i64) -> i64 {\n    return x;\n}\n";
    let out2 = run_honkfmt(&["--check"], Some(canon));
    assert_eq!(
        out2.status.code(),
        Some(0),
        "expected exit 0 on canonical stdin; stderr={}",
        String::from_utf8_lossy(&out2.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out2.stdout), "");
}

#[test]
fn honkfmt_explicit_non_honk_file() {
    let dir = std::env::temp_dir().join(format!("honkfmt_cli_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    let file = dir.join("snippet.txt");
    fs::write(&file, "fn g(x:i64)->i64{return x;}\n").expect("write temp file");
    let file_str = file.to_string_lossy().into_owned();

    let check1 = run_honkfmt(&["--check", &file_str], None);
    assert_eq!(
        check1.status.code(),
        Some(1),
        "expected exit 1 on unformatted non-.honk file; stderr={}",
        String::from_utf8_lossy(&check1.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&check1.stdout).replace("\r\n", "\n"),
        format!("{file_str}\n")
    );

    let fmt = run_honkfmt(&[&file_str], None);
    assert_eq!(
        fmt.status.code(),
        Some(0),
        "expected exit 0 formatting non-.honk file; stderr={}",
        String::from_utf8_lossy(&fmt.stderr)
    );
    let formatted = fs::read_to_string(&file)
        .expect("read formatted file")
        .replace("\r\n", "\n");
    assert_eq!(formatted, "fn g(x: i64) -> i64 {\n    return x;\n}\n");

    let check2 = run_honkfmt(&["--check", &file_str], None);
    assert_eq!(check2.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&check2.stdout), "");

    let _ = fs::remove_dir_all(&dir);
}
