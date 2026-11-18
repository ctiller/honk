//! Gate: a batch build publishes only its finished executable into the shared
//! cache directory, so a concurrent run never reads a half-written unit or
//! runs a half-written program (testing.md: runs share no scratch files).

use std::path::{Path, PathBuf};

use honk0::toolchain::{build_single, compile_c_programs, ensure_runtime_object, find_toolchain};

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

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// The single-program fallback publishes only its executable too, and a
/// build that fails, batch or single, leaves nothing in the shared cache.
#[test]
fn single_builds_publish_only_the_executable_and_failures_leave_nothing() {
    let cache = repo_root()
        .join("target")
        .join("cache-publish-single")
        .join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&cache);
    let tc = find_toolchain(&cache).expect("a C toolchain");
    let rt = ensure_runtime_object(tc, &cache).expect("runtime object");
    let good =
        "int main(int argc, char **argv) {\n    (void)argc;\n    (void)argv;\n    return 0;\n}\n";
    let dir = cache.join("single").join("good");
    let exe = build_single(tc, good, &rt, &dir).expect("single builds");
    let want = if cfg!(windows) { "prog.exe" } else { "prog" };
    assert_eq!(exe, dir.join(want));
    assert_eq!(
        names_in(&dir),
        vec![want.to_string()],
        "single dir holds more than the executable"
    );

    let bad = "int main(void) { return undeclared; }\n";
    let dir = cache.join("single").join("bad");
    assert!(build_single(tc, bad, &rt, &dir).is_err());
    assert!(
        names_in(&dir).is_empty(),
        "a failed single build left {:?}",
        names_in(&dir)
    );
    let bad_main =
        "#include <stdio.h>\nint main(int argc, char **argv) {\n    return undeclared;\n}\n";
    assert!(compile_c_programs(tc, &[bad_main.to_string()], &rt, &cache).is_err());
    for entry in std::fs::read_dir(cache.join("batches"))
        .expect("batches")
        .flatten()
    {
        assert!(
            names_in(&entry.path()).is_empty(),
            "a failed batch left {:?}",
            names_in(&entry.path())
        );
    }
    let _ = std::fs::remove_dir_all(&cache);
}

/// Generated programs expose evaluator entries even when their main is empty.
/// Batch linking must isolate those entries, including pending embed paths.
#[test]
fn generated_program_evaluators_are_private_to_each_batch_unit() {
    honk0::cli_build::on_compiler_stack(|| {
        let root = repo_root();
        let cache = root
            .join("target")
            .join("cache-publish-evaluators")
            .join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&cache);
        std::fs::create_dir_all(&cache).unwrap();
        let tc = find_toolchain(&cache).expect("a C toolchain");
        let rt = ensure_runtime_object(tc, &cache).expect("runtime object");
        let mut sources = Vec::new();
        for status in [3, 4] {
            let path = cache.join(format!("program_{status}.honk"));
            let src = format!(
                "let path: const u8[:] = \"unused\";\nprogram main() -> i64 / {{}} {{ {status} }}\n"
            );
            std::fs::write(&path, &src).unwrap();
            let (_, mut ast) = honk0::runner::check_file(
                &path,
                &[root.join("stdlib")],
                false,
                false,
            )
            .unwrap();
            assert!(ast.diagnostics.is_empty(), "{:?}", ast.diagnostics);
            // Keep a pending path so actual codegen emits the auxiliary entry.
            let path_var = ast
                .vardefs
                .iter()
                .position(|v| v.name == "path")
                .unwrap();
            ast.embed_paths.push(path_var);
            let (c, _) =
                honk0::exec::compile_ast_to_c(&path, &src, &mut ast, false, true).unwrap();
            assert!(c.contains("int gs_eval_paths_entry("));
            sources.push(c);
        }
        let exe = compile_c_programs(tc, &sources, &rt, &cache).expect("generated batch links");
        for (unit, status) in [3, 4].into_iter().enumerate() {
            let result = std::process::Command::new(&exe)
                .arg(unit.to_string())
                .status()
                .unwrap();
            assert_eq!(result.code(), Some(status));
        }
        let _ = std::fs::remove_dir_all(&cache);
    });
}
