//! Gate: a batch build publishes only its finished executable into the shared
//! cache directory, so a concurrent run never reads a half-written unit or
//! runs a half-written program (testing.md: runs share no scratch files).

use std::path::{Path, PathBuf};

use honk0::toolchain::{compile_c_programs, ensure_runtime_object, find_toolchain};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn batch_build_publishes_only_the_executable() {
    let cache = repo_root()
        .join("target")
        .join("cache-publish")
        .join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&cache);
    let tc = find_toolchain(&cache).expect("a C toolchain");
    let rt = ensure_runtime_object(tc, &cache).expect("runtime object");
    let prog = |n: i32| {
        format!(
            "#include <stdio.h>\nint main(int argc, char **argv) {{\n    (void)argc;\n    (void)argv;\n    return {n};\n}}\n"
        )
    };
    let exe = compile_c_programs(tc, &[prog(3), prog(4)], &rt, &cache).expect("batch builds");
    let dir = exe.parent().expect("batch dir");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read batch dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let want = if cfg!(windows) { "batch.exe" } else { "batch" };
    assert_eq!(
        names,
        vec![want.to_string()],
        "shared batch dir holds more than the executable"
    );
    let _ = std::fs::remove_dir_all(&cache);
}
