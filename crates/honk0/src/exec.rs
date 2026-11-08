use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ast::Ast;
use crate::baseline::{Failure, SuiteStats};
use crate::codegen::CodeGen;
use crate::dump::dump_ast;
use crate::frontmatter::{Frontmatter, split_frontmatter};
use crate::jit::{execute_jit_shard, run_command_bounded};
use crate::loader::parse_program;
use crate::runner::{collect_suite_files, load_rules, verify_source_typecheck};
use crate::runtime::{runtime_file_text, runtime_version};
use crate::toolchain::{
    Toolchain, assemble_c, assemble_jit_c, compile_c_programs, ensure_runtime_object,
    extract_runtime_defines, find_toolchain, fnv1a_hex16, stack_config_of,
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
) -> Result<(String, String), String> {
    let cdefines = extract_runtime_defines(src);
    let stack_cfg = stack_config_of(&cdefines);
    let runtime_ext = runtime_file_text("runtime_ext.h");
    let fname = path.to_string_lossy().replace('\\', "/");
    let cg = CodeGen::generate(ast, &runtime_ext, false, library, stack_cfg.maxstacks);
    let c_text = assemble_c(&fname, &cg, &cdefines, separate);
    let header = if library {
        cg.export_header()
    } else {
        String::new()
    };
    if let Some(e) = crate::cli::first_error(cg.ast) {
        return Err(e);
    }
    Ok((c_text, header))
}

/// The program's JIT C, if it compiles and the JIT can run it.
/// The program as JIT C, to run its global initializers alone (language
/// §11.1): also for a program that is not itself run under the JIT (one
/// that uses threads or C defines), since only the initializers run.
pub fn jit_c_for(path: &Path, src: &str, ast: &mut Ast) -> Result<String, String> {
    let cdefines = extract_runtime_defines(src);
    let stack_cfg = stack_config_of(&cdefines);
    let runtime_ext = runtime_file_text("runtime_ext.h");
    let fname = path.to_string_lossy().replace('\\', "/");
    let mut reach = vec![false; ast.fnspecs.len()];
    let mut node_stk = ast.globals.clone();
    while let Some(n) = node_stk.pop() {
        if let Some(ci) = &ast.nodes[n].call_info {
            let callees = ci
                .spec
                .into_iter()
                .chain(ci.dispatch.iter().copied())
                .chain(ci.fmt_specs.iter().map(|&(_, k)| k));
            for sp in callees {
                if !reach[sp] {
                    reach[sp] = true;
                    if let Some(body) = ast.fnspecs[sp].body {
                        node_stk.push(body);
                    }
                }
            }
            node_stk.extend(ci.default_init);
        }
        crate::clone::walk::run_children(ast, n, |c| node_stk.push(c));
    }
    let saved_live: Vec<bool> = ast.fnspecs.iter().map(|s| s.live).collect();
    let saved_export: Vec<bool> = ast.functions.iter().map(|f| f.is_export).collect();
    for (sp, spec) in ast.fnspecs.iter_mut().enumerate() {
        spec.live &= reach[sp];
    }
    for f in &mut ast.functions {
        f.is_export = false;
    }
    let cg = CodeGen::generate(ast, &runtime_ext, false, false, stack_cfg.maxstacks);
    let c_out = if cg.ast.diagnostics.is_empty() {
        Ok(format!(
            "#define GS_TLS\n{}",
            assemble_jit_c(&fname, &cg, &cdefines)
        ))
    } else {
        Err(format_ast_diags(cg.ast))
    };
    for (spec, live) in ast.fnspecs.iter_mut().zip(saved_live) {
        spec.live = live;
    }
    for (f, ex) in ast.functions.iter_mut().zip(saved_export) {
        f.is_export = ex;
    }
    c_out
}

pub fn compile_ast_for_exec(
    path: &Path,
    src: &str,
    ast: &mut Ast,
) -> Result<(String, Option<String>), String> {
    let cdefines = extract_runtime_defines(src);
    let stack_cfg = stack_config_of(&cdefines);
    let runtime_ext = runtime_file_text("runtime_ext.h");
    let fname = path.to_string_lossy().replace('\\', "/");
    let cg = CodeGen::generate(ast, &runtime_ext, false, false, stack_cfg.maxstacks);
    let c_text = assemble_c(&fname, &cg, &cdefines, true);
    let allow_jit = !cg.usesthreads && cdefines.is_empty() && !src.contains("// no-jit");
    let jit_text = allow_jit.then(|| assemble_jit_c(&fname, &cg, &cdefines));
    if !cg.ast.diagnostics.is_empty() {
        return Err(format_ast_diags(cg.ast));
    }
    Ok((c_text, jit_text))
}

fn verify_roundtrip_and_compile_dump(
    path: &Path,
    orig_src: &str,
    dumped: &str,
    fm: &Frontmatter,
    stdlib_dirs: &[PathBuf],
    run_dump: bool,
) -> Result<Option<ExecJob>, String> {
    let mut again = Ast::new();
    if !parse_program(path, dumped, &mut again, stdlib_dirs) || !again.diagnostics.is_empty() {
        if std::env::var_os("HONK0_SHOW_DUMP").is_some() {
            eprintln!("{dumped}");
        }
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
    crate::erase_proofs::erase_proofs(&mut again);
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
) -> Result<(bool, Vec<ExecJob>), String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fm = split_frontmatter(&src)
        .map_err(|e| format!("{}: frontmatter error: {e}", path.display()))?;
    let is_parse_only = src.contains("\n// parse-only:") || src.starts_with("// parse-only:");
    let is_dump_runtime = src.contains("\n// dump-runtime") || src.starts_with("// dump-runtime");

    if !fm.present || fm.expect.as_deref() != Some("ok") || is_parse_only {
        let is_reject = verify_source_typecheck(path, &src, repo_root, stdlib_dirs)?;
        if is_parse_only && fm.expect.as_deref() == Some("ok") {
            let mut ast = Ast::new();
            parse_program(path, &src, &mut ast, stdlib_dirs);
            let mut dumped = String::new();
            dump_ast(&ast, &mut dumped);
            verify_roundtrip_and_compile_dump(path, &src, &dumped, &fm, stdlib_dirs, false)?;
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
    crate::erase_proofs::erase_proofs(&mut ast);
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
            verify_roundtrip_and_compile_dump(path, &src, &dumped, &fm, stdlib_dirs, true)?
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
            let exe_path = crate::toolchain::build_single(tc, &job.c_src, rt_obj, &dir)
                .map_err(|e| format!("{}: {e}", job.label))?;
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
    native: bool,
) -> Result<SuiteStats, Vec<String>> {
    let files = collect_suite_files(repo_root);
    let (baseline, mut failures) = load_rules(repo_root, native, &files)?;
    let front_results: Vec<Result<(bool, Vec<ExecJob>), String>> = files
        .par_iter()
        .map(|path| {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_file_for_suite(path, repo_root, stdlib_dirs)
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
    // Every failure is reported: the programs and tool cases still run when
    // a case failed its checks (a program that failed them has no job).

    // Absolute, since programs run in a directory of their own.
    let abs_root = std::path::absolute(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    let cache_dir = crate::toolchain::cache_root();
    // A directory of this run's own: the programs' working directory and the
    // JIT shards, so concurrent runs never share scratch files (testing.md).
    let scratch = crate::toolchain::scratch_dir("run").map_err(|e| vec![e])?;
    let run_dir = scratch.path().to_path_buf();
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

    let (tools, tool_failures) = crate::tool_cases::run_tool_cases(&abs_root, &files);
    failures.extend(tool_failures);

    let known = baseline.settle(failures, true)?;
    Ok(SuiteStats {
        total: total_checked,
        rejected: reject_verified,
        executed,
        tools,
        known,
    })
}
