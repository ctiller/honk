use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ast::Ast;
use crate::baseline::{Failure, SuiteStats};
use crate::codegen::CodeGen;
use crate::dump::dump_ast;
use crate::frontmatter::{Frontmatter, split_frontmatter};
use crate::jit::{execute_jit_shard, run_command_bounded, run_jit};
use crate::loader::parse_program;
use crate::runner::{check_file, collect_suite_files, load_rules, verify_source_typecheck};
use crate::runtime::{runtime_file_text, runtime_version};
use crate::toolchain::{
    Toolchain, assemble_c, assemble_jit_c, compile_c_executable, compile_c_programs,
    ensure_runtime_object, extract_runtime_defines, find_toolchain, fnv1a_hex8, fnv1a_hex16,
    stack_config_of,
};

pub struct ExecJob {
    pub label: String,
    pub path: PathBuf,
    pub fm: Frontmatter,
    pub c_src: String,
    pub jit_c_src: Option<String>,
}

fn format_ast_diags(ast: &Ast) -> String {
    let mut out = String::new();
    for (i, d) in ast.diagnostics.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let fname = ast
            .sources
            .get(d.file_idx)
            .map(|(n, _)| n.as_str())
            .unwrap_or("<input>");
        out.push_str(&format!(
            "{fname}:{}:{}: error: {}",
            d.line, d.col, d.message
        ));
    }
    out
}

pub fn compile_ast_to_c(
    path: &Path,
    src: &str,
    ast: &mut Ast,
    library: bool,
    separate: bool,
) -> Result<String, String> {
    let cdefines = extract_runtime_defines(src);
    let stack_cfg = stack_config_of(&cdefines);
    let runtime_ext = runtime_file_text("runtime_ext.h");
    let fname = path.to_string_lossy().replace('\\', "/");
    let cg = CodeGen::generate(ast, &runtime_ext, &[], false, library, stack_cfg.maxstacks);
    let c_text = assemble_c(&fname, &cg, &cdefines, separate);
    if !cg.ast.diagnostics.is_empty() {
        return Err(format_ast_diags(cg.ast));
    }
    Ok(c_text)
}

fn compile_ast_for_exec(
    path: &Path,
    src: &str,
    ast: &mut Ast,
) -> Result<(String, Option<String>), String> {
    let cdefines = extract_runtime_defines(src);
    let stack_cfg = stack_config_of(&cdefines);
    let runtime_ext = runtime_file_text("runtime_ext.h");
    let fname = path.to_string_lossy().replace('\\', "/");
    let cg = CodeGen::generate(ast, &runtime_ext, &[], false, false, stack_cfg.maxstacks);
    let c_text = assemble_c(&fname, &cg, &cdefines, true);
    let allow_jit = !cg.usesthreads && cdefines.is_empty() && !src.contains("// no-jit");
    let jit_text = allow_jit.then(|| assemble_jit_c(&fname, &cg, &cdefines));
    if !cg.ast.diagnostics.is_empty() {
        return Err(format_ast_diags(cg.ast));
    }
    Ok((c_text, jit_text))
}

pub fn build_file(
    path: &Path,
    out: Option<&Path>,
    stdlib_dirs: &[PathBuf],
    admit: bool,
    library: bool,
    cache_dir: &Path,
) -> Result<PathBuf, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (_, mut ast) = check_file(path, stdlib_dirs, admit, library, library)?;
    if !ast.diagnostics.is_empty() {
        return Err(format_ast_diags(&ast));
    }
    if let Some(out_path) = out
        && out_path.extension().is_some_and(|e| e == "c")
    {
        let c_text = compile_ast_to_c(path, &src, &mut ast, library, false)?;
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(out_path, c_text)
            .map_err(|e| format!("cannot write {}: {e}", out_path.display()))?;
        return Ok(out_path.to_path_buf());
    }
    let exe_path = match out {
        Some(p) => p.to_path_buf(),
        None => path.with_extension(if cfg!(windows) { "exe" } else { "" }),
    };
    let tc = find_toolchain(cache_dir)?;
    let rt_obj = ensure_runtime_object(tc, cache_dir)?;
    let c_text = compile_ast_to_c(path, &src, &mut ast, library, true)?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("program");
    let build_dir = cache_dir
        .join("build")
        .join(format!("{stem}-{}", fnv1a_hex8(&c_text)));
    std::fs::create_dir_all(&build_dir)
        .map_err(|e| format!("cannot create {}: {e}", build_dir.display()))?;
    let c_path = build_dir.join(format!("{stem}.c"));
    std::fs::write(&c_path, &c_text)
        .map_err(|e| format!("cannot write {}: {e}", c_path.display()))?;
    compile_c_executable(tc, &c_path, Some(&rt_obj), &exe_path, &build_dir)?;
    Ok(exe_path)
}

pub fn run_file(
    path: &Path,
    args: &[String],
    stdlib_dirs: &[PathBuf],
    admit: bool,
    cache_dir: &Path,
) -> Result<i32, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (_, mut ast) = check_file(path, stdlib_dirs, admit, false, false)?;
    if !ast.diagnostics.is_empty() {
        return Err(format_ast_diags(&ast));
    }
    let (c_text, jit_text) = compile_ast_for_exec(path, &src, &mut ast)?;
    if let Some(jit_c) = jit_text {
        return run_jit(&jit_c, path, args);
    }
    let tc = find_toolchain(cache_dir)?;
    let rt_obj = ensure_runtime_object(tc, cache_dir)?;
    let key = format!("{}|{}|{c_text}", tc.id, runtime_version());
    let run_dir = cache_dir.join("run").join(fnv1a_hex16(key.as_bytes()));
    let exe_name = if cfg!(windows) { "prog.exe" } else { "prog" };
    let exe_path = run_dir.join(exe_name);
    if !exe_path.is_file() {
        std::fs::create_dir_all(&run_dir)
            .map_err(|e| format!("cannot create {}: {e}", run_dir.display()))?;
        let c_path = run_dir.join("prog.c");
        std::fs::write(&c_path, &c_text)
            .map_err(|e| format!("cannot write {}: {e}", c_path.display()))?;
        let tmp_exe = run_dir.join(if cfg!(windows) {
            "prog_tmp.exe"
        } else {
            "prog_tmp"
        });
        let _ = std::fs::remove_file(&tmp_exe);
        compile_c_executable(tc, &c_path, Some(&rt_obj), &tmp_exe, &run_dir)?;
        std::fs::rename(&tmp_exe, &exe_path)
            .map_err(|e| format!("cannot publish {}: {e}", exe_path.display()))?;
    }
    let status = Command::new(&exe_path)
        .args(args)
        .status()
        .map_err(|e| format!("failed to execute {}: {e}", exe_path.display()))?;
    Ok(status.code().unwrap_or(1))
}

fn verify_roundtrip_and_compile_dump(
    path: &Path,
    orig_src: &str,
    dumped: &str,
    fm: &Frontmatter,
    stdlib_dirs: &[PathBuf],
    admit: bool,
    run_dump: bool,
) -> Result<Option<ExecJob>, String> {
    let mut again = Ast::new();
    if !parse_program(path, dumped, &mut again, stdlib_dirs) || !again.diagnostics.is_empty() {
        return Err(format!(
            "{}: the dump does not parse again:\n{}",
            path.display(),
            format_ast_diags(&again)
        ));
    }
    let mut redumped = String::new();
    dump_ast(&again, &mut redumped);
    if redumped != dumped {
        return Err(format!("{}: the dump does not roundtrip", path.display()));
    }
    if !run_dump {
        return Ok(None);
    }
    crate::erase_proofs::erase_proofs(&mut again, admit);
    if again.diagnostics.is_empty() {
        crate::lower_effects::lower_effects(&mut again);
    }
    if again.diagnostics.is_empty() {
        crate::typecheck::typecheck_program(&mut again, false, false);
    }
    if again.diagnostics.is_empty() {
        crate::optimize::Optimizer::run(&mut again, 2);
        let mut bce = crate::bce::Bce::new(&mut again);
        bce.run_all();
        if !bce.checkfree_fails.is_empty() {
            let err = bce.checkfree_error();
            again.diagnostics.extend(err.diags);
        }
    }
    if !again.diagnostics.is_empty() {
        return Err(format!(
            "{} (dump): unexpected typecheck error: {}",
            path.display(),
            format_ast_diags(&again)
        ));
    }
    let (c_src, jit_c_src) = compile_ast_for_exec(path, orig_src, &mut again)
        .map_err(|e| format!("{} (dump): codegen error: {e}", path.display()))?;
    Ok(Some(ExecJob {
        label: format!("{} (dump-runtime)", path.display()),
        path: path.to_path_buf(),
        fm: fm.clone(),
        c_src,
        jit_c_src,
    }))
}

fn check_file_for_suite(
    path: &Path,
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
    admit: bool,
) -> Result<(bool, Vec<ExecJob>), String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fm = split_frontmatter(&src)
        .map_err(|e| format!("{}: frontmatter error: {e}", path.display()))?;
    let is_parse_only = src.contains("\n// parse-only:") || src.starts_with("// parse-only:");
    let is_dump_runtime = src.contains("\n// dump-runtime") || src.starts_with("// dump-runtime");

    if !fm.present || fm.expect.as_deref() != Some("ok") || is_parse_only {
        let is_reject = verify_source_typecheck(path, &src, repo_root, stdlib_dirs, admit)?;
        if is_parse_only && fm.expect.as_deref() == Some("ok") {
            let mut ast = Ast::new();
            parse_program(path, &src, &mut ast, stdlib_dirs);
            let mut dumped = String::new();
            dump_ast(&ast, &mut dumped);
            verify_roundtrip_and_compile_dump(path, &src, &dumped, &fm, stdlib_dirs, admit, false)?;
        }
        return Ok((is_reject, Vec::new()));
    }

    let mut ast = Ast::new();
    parse_program(path, &src, &mut ast, stdlib_dirs);
    if !ast.diagnostics.is_empty() {
        let d = &ast.diagnostics[0];
        return Err(format!(
            "{}: unexpected parse error at {}:{}: {}",
            path.display(),
            d.line,
            d.col,
            d.message
        ));
    }
    let mut dumped = String::new();
    if is_dump_runtime {
        dump_ast(&ast, &mut dumped);
    }
    crate::erase_proofs::erase_proofs(&mut ast, admit);
    if ast.diagnostics.is_empty() {
        crate::lower_effects::lower_effects(&mut ast);
    }
    if ast.diagnostics.is_empty() {
        crate::typecheck::typecheck_program(&mut ast, false, false);
    }
    if ast.diagnostics.is_empty() {
        let has_bce = src.contains("// bce:");
        crate::optimize::Optimizer::run(&mut ast, if has_bce { 1 } else { 2 });
        let mut bce = crate::bce::Bce::new(&mut ast);
        bce.run_all();
        if !bce.checkfree_fails.is_empty() {
            let err = bce.checkfree_error();
            ast.diagnostics.extend(err.diags);
        } else if has_bce {
            let fails = bce.verify_annotations();
            if fails > 0 {
                return Err(format!(
                    "{}: bce-test: {fails} annotation failure(s)",
                    path.display()
                ));
            }
        }
    }
    if !ast.diagnostics.is_empty() {
        let d = &ast.diagnostics[0];
        return Err(format!(
            "{}: expected ok, got typecheck error at {}:{}: {}",
            path.display(),
            d.line,
            d.col,
            d.message
        ));
    }
    let (c_src, jit_c_src) = compile_ast_for_exec(path, &src, &mut ast)
        .map_err(|e| format!("{}: codegen error: {e}", path.display()))?;
    let mut jobs = vec![ExecJob {
        label: path.display().to_string(),
        path: path.to_path_buf(),
        fm: fm.clone(),
        c_src,
        jit_c_src,
    }];
    if is_dump_runtime
        && let Some(dump_job) =
            verify_roundtrip_and_compile_dump(path, &src, &dumped, &fm, stdlib_dirs, admit, true)?
    {
        jobs.push(dump_job);
    }
    Ok((false, jobs))
}

fn preview_text(s: &str) -> String {
    const MAX: usize = 2048;
    if s.len() <= MAX {
        s.to_string()
    } else {
        let mut end = MAX;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}... (truncated, {} bytes total)", &s[..end], s.len())
    }
}

fn decode_bounded(raw: &[u8]) -> String {
    const CAP: usize = 262_144;
    if raw.len() <= CAP {
        String::from_utf8_lossy(raw).replace("\r\n", "\n")
    } else {
        let mut s = String::from_utf8_lossy(&raw[..4096]).replace("\r\n", "\n");
        s.push_str(&format!("... (truncated from {} bytes)", raw.len()));
        s
    }
}

fn verify_job_output(
    job: &ExecJob,
    exit_code: i32,
    raw_stdout: &[u8],
    raw_stderr: &[u8],
) -> Result<(), String> {
    let stdout = decode_bounded(raw_stdout);
    let stderr = decode_bounded(raw_stderr);
    let want_exit = job.fm.exit.unwrap_or(0) as i32;
    if exit_code != want_exit {
        return Err(format!(
            "{}: expected exit code {want_exit}, got {exit_code}\n--- stdout:\n{}\n--- stderr:\n{}",
            job.label,
            preview_text(&stdout),
            preview_text(&stderr)
        ));
    }
    if let Some(we) = job.fm.wrong_exit
        && exit_code == we as i32
    {
        return Err(format!(
            "{}: matched negative oracle wrong_exit {we}",
            job.label
        ));
    }
    if let Some(want_err) = &job.fm.stderr {
        for marker in want_err.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if !stderr.contains(marker) {
                return Err(format!(
                    "{}: stderr missing expected substring {marker:?}\n--- got stderr:\n{}",
                    job.label,
                    preview_text(&stderr)
                ));
            }
        }
    }
    if let Some(wrong_err) = &job.fm.wrong_stderr {
        let mut markers = wrong_err.lines().map(str::trim).filter(|l| !l.is_empty());
        if markers.clone().next().is_some() && markers.all(|m| stderr.contains(m)) {
            return Err(format!(
                "{}: matched negative oracle wrong_stderr\n--- got stderr:\n{}",
                job.label,
                preview_text(&stderr)
            ));
        }
    }
    if let Some(want_out) = &job.fm.stdout {
        let want = want_out.trim_end_matches('\n');
        let got = stdout.trim_end_matches('\n');
        if got != want {
            return Err(format!(
                "{}: stdout mismatch\n--- got:\n{}\n--- want:\n{}",
                job.label,
                preview_text(got),
                preview_text(want)
            ));
        }
    }
    if let Some(wrong_out) = &job.fm.wrong_stdout {
        let wrong = wrong_out.trim_end_matches('\n');
        let got = stdout.trim_end_matches('\n');
        if got == wrong {
            return Err(format!(
                "{}: matched negative oracle wrong_stdout",
                job.label
            ));
        }
    }
    Ok(())
}

fn execute_chunk(
    chunk: &[ExecJob],
    tc: &Toolchain,
    rt_obj: &Path,
    cache_dir: &Path,
    cwd: &Path,
) -> Vec<Result<(), String>> {
    let sources: Vec<String> = chunk.iter().map(|j| j.c_src.clone()).collect();
    if let Ok(batch_exe) = compile_c_programs(tc, &sources, rt_obj, cache_dir) {
        return (0..chunk.len())
            .into_par_iter()
            .map(|k| {
                let job = &chunk[k];
                let mut cmd = Command::new(&batch_exe);
                cmd.arg(k.to_string()).current_dir(cwd);
                let (code, stdout, stderr) =
                    run_command_bounded(&mut cmd, &job.label, job.fm.timeout_duration())?;
                verify_job_output(job, code, &stdout, &stderr)
            })
            .collect();
    }
    chunk
        .par_iter()
        .map(|job| {
            let key = format!("{}|{}|{}", tc.id, runtime_version(), job.c_src);
            let dir = cache_dir.join("single").join(fnv1a_hex16(key.as_bytes()));
            let exe_name = if cfg!(windows) { "prog.exe" } else { "prog" };
            let exe_path = dir.join(exe_name);
            if !exe_path.is_file() {
                // Built apart and renamed in whole, so a concurrent run never
                // runs or overwrites a half-written program.
                let build = dir.join(crate::toolchain::unique_name("build"));
                let _ = std::fs::create_dir_all(&build);
                let c_path = build.join("prog.c");
                std::fs::write(&c_path, &job.c_src)
                    .map_err(|e| format!("{}: cannot write C: {e}", job.label))?;
                let built = build.join(exe_name);
                compile_c_executable(tc, &c_path, Some(rt_obj), &built, &build)
                    .map_err(|e| format!("{}: {e}", job.label))?;
                std::fs::rename(&built, &exe_path)
                    .map_err(|e| format!("{}: cannot publish: {e}", job.label))?;
                let _ = std::fs::remove_dir_all(&build);
            }
            let mut cmd = Command::new(&exe_path);
            cmd.current_dir(cwd);
            let (code, stdout, stderr) =
                run_command_bounded(&mut cmd, &job.label, job.fm.timeout_duration())?;
            verify_job_output(job, code, &stdout, &stderr)
        })
        .collect()
}

pub fn run_full_suite(
    repo_root: &Path,
    stdlib_dirs: &[PathBuf],
    admit: bool,
    native: bool,
) -> Result<SuiteStats, Vec<String>> {
    let files = collect_suite_files(repo_root);
    let (baseline, mut failures) = load_rules(repo_root, native, &files)?;
    let front_results: Vec<Result<(bool, Vec<ExecJob>), String>> = files
        .par_iter()
        .map(|path| {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_file_for_suite(path, repo_root, stdlib_dirs, admit)
            }));
            match res {
                Ok(r) => r,
                Err(payload) => {
                    let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                        (*s).to_string()
                    } else if let Some(s) = payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "unknown panic".to_string()
                    };
                    Err(format!("{}: panic: {msg}", path.display()))
                }
            }
        })
        .collect();

    let mut total_checked = 0;
    let mut reject_verified = 0;
    let mut jit_jobs = Vec::new();
    let mut native_jobs = Vec::new();

    for (path, res) in files.iter().zip(front_results) {
        total_checked += 1;
        match res {
            Ok((is_reject, file_jobs)) => {
                if is_reject {
                    reject_verified += 1;
                }
                for job in file_jobs {
                    if job.jit_c_src.is_some() && !native {
                        jit_jobs.push(job);
                    } else {
                        native_jobs.push(job);
                    }
                }
            }
            Err(e) => failures.push(Failure::new(path, e)),
        }
    }
    if baseline.has_unlisted(&failures) {
        return Err(baseline.settle(failures, false).err().unwrap_or_default());
    }

    // Absolute, since programs run in a directory of their own.
    let abs_root = std::path::absolute(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    let cache_dir = abs_root.join("target").join("honk0-cache");
    // A directory of this run's own: the programs' working directory and the
    // JIT shards, so concurrent runs never share scratch files (testing.md).
    let run_dir = run_scratch_dir(&abs_root);
    let cwd = run_dir.join("cwd");
    let _ = std::fs::create_dir_all(&cwd);
    let mut executed = 0;

    if !jit_jobs.is_empty() {
        let num_workers = rayon::current_num_threads().max(1);
        let shard_size = jit_jobs.len().div_ceil(num_workers).max(1);
        let shards: Vec<&[ExecJob]> = jit_jobs.chunks(shard_size).collect();
        let jit_results: Vec<Result<(), String>> = shards
            .par_iter()
            .enumerate()
            .flat_map(|(shard_id, shard)| {
                let items: Vec<(String, PathBuf, String, std::time::Duration)> = shard
                    .iter()
                    .map(|j| {
                        (
                            j.label.clone(),
                            // Absolute: the worker runs elsewhere and derives
                            // resource_dir() from it.
                            std::path::absolute(&j.path).unwrap_or_else(|_| j.path.clone()),
                            j.jit_c_src.clone().unwrap(),
                            j.fm.timeout_duration(),
                        )
                    })
                    .collect();
                let raw = execute_jit_shard(shard_id, &items, &run_dir, &cwd);
                shard
                    .iter()
                    .zip(raw)
                    .map(|(job, r)| {
                        let (code, stdout, stderr) = r?;
                        verify_job_output(job, code, &stdout, &stderr)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        for (job, res) in jit_jobs.iter().zip(jit_results) {
            executed += 1;
            if let Err(e) = res {
                failures.push(Failure::new(&job.path, e));
            }
        }
    }

    if !native_jobs.is_empty() {
        let tc = find_toolchain(&cache_dir).map_err(|e| vec![e])?;
        let rt_obj = ensure_runtime_object(tc, &cache_dir).map_err(|e| vec![e])?;
        let chunks: Vec<&[ExecJob]> = native_jobs.chunks(32).collect();
        let native_results: Vec<Result<(), String>> = chunks
            .par_iter()
            .flat_map(|chunk| execute_chunk(chunk, tc, &rt_obj, &cache_dir, &cwd))
            .collect();
        for (job, res) in native_jobs.iter().zip(native_results) {
            executed += 1;
            if let Err(e) = res {
                failures.push(Failure::new(&job.path, e));
            }
        }
    }

    let _ = std::fs::remove_dir_all(&run_dir);
    let known = baseline.settle(failures, true)?;
    Ok(SuiteStats {
        total: total_checked,
        rejected: reject_verified,
        executed,
        known,
    })
}

/// A fresh, empty directory for one run under target/honk0-runs.
fn run_scratch_dir(repo_root: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    repo_root
        .join("target")
        .join("honk0-runs")
        .join(format!("{}-{nanos}", std::process::id()))
}
