//! `build` and `run` (tools §7.1). They write only the outputs the
//! command names: intermediate files go in a temporary directory removed
//! afterwards, and what is cached goes under `toolchain::cache_root`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ast::Ast;
use crate::cli::{
    first_error, plain_error, read_error, sorry_total, sorry_warnings, warning_lines, write_error,
};
use crate::exec::{compile_ast_for_exec, compile_ast_to_c};
use crate::jit::run_jit;
use crate::runner::check_file;
use crate::runtime::runtime_version;
use crate::toolchain::{
    CC_STRICT, Toolchain, cache_root, compile_c_executable, ensure_runtime_object, find_toolchain,
    fnv1a_hex16, scratch_dir,
};

pub struct BuildOptions<'a> {
    pub out: Option<&'a Path>,
    /// `--lib`: a static archive for a C host.
    pub lib: bool,
    /// `--header <h>`: a library, and its header (language §7.11).
    pub header: Option<&'a Path>,
    /// honk0's own `--release`: the host C compiler rather than the
    /// embedded tcc.
    pub release: bool,
}

/// The file's name without `.honk` (tools §7.1).
fn base_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| "main".to_string(), |n| n.to_string_lossy().into_owned());
    name.strip_suffix(".honk").unwrap_or(&name).to_string()
}

/// `build`'s default output (tools §7.1): the file's name without
/// `.honk`, or for a library `lib`, that, and `.a`, in the working
/// directory.
pub fn default_output(path: &Path, lib: bool) -> PathBuf {
    let name = base_name(path);
    if lib {
        PathBuf::from(format!("lib{name}.a"))
    } else {
        PathBuf::from(name)
    }
}

/// Whether the default output would be the input file itself, a usage
/// error (tools §7.1): the same path, before any file is read.
pub fn default_is_input(path: &Path, lib: bool) -> bool {
    let abs = |p: &Path| std::path::absolute(p).ok().map(|a| crate::cli::normal(&a));
    let out = default_output(path, lib);
    abs(&out).is_some_and(|o| abs(path) == Some(o))
        || matches!((out.canonicalize(), path.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

fn write_output(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| write_error(path, &e))
}

/// A C compiler's failure, its output on the lines after (tools §7.2).
fn cc_failed(detail: &str) -> String {
    plain_error("the C compiler failed", detail)
}

fn toolchain() -> Result<&'static Toolchain, String> {
    find_toolchain(&cache_root()).map_err(|e| plain_error(&e, ""))
}

fn runtime_object(tc: &Toolchain) -> Result<PathBuf, String> {
    ensure_runtime_object(tc, &cache_root()).map_err(|e| cc_failed(&e))
}

/// Whether `HONK_CC` names the compiler to use (tools §7.1).
fn honk_cc_set() -> bool {
    std::env::var_os("HONK_CC").is_some_and(|v| !v.is_empty())
}

fn run_tool(cmd: &mut Command, what: &str) -> Result<(), String> {
    let out = cmd
        .output()
        .map_err(|e| plain_error(&format!("cannot run {what}: {}", e.kind()), ""))?;
    if out.status.success() {
        return Ok(());
    }
    Err(cc_failed(&format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )))
}

/// Compiles the library's C and the runtime into the static archive `out`.
fn build_archive(tc: &Toolchain, c_text: &str, rt_obj: &Path, out: &Path) -> Result<(), String> {
    let scratch = scratch_dir("lib")?;
    let msvc = tc.style == "msvc";
    let c_path = scratch.path().join("lib.c");
    let obj = scratch.path().join(if msvc { "lib.obj" } else { "lib.o" });
    std::fs::write(&c_path, c_text).map_err(|e| write_error(&c_path, &e))?;
    let mut cc = Command::new(&tc.cc);
    cc.envs(&tc.env_overrides);
    if msvc {
        cc.args(["/nologo", "/O1", "/c"])
            .arg(&c_path)
            .arg(format!("/Fo:{}", obj.display()));
    } else {
        cc.args(CC_STRICT)
            .args(["-O1", "-c"])
            .arg(&c_path)
            .arg("-o")
            .arg(&obj);
    }
    run_tool(&mut cc, &tc.cc)?;
    let staged = scratch.path().join("out.a");
    let mut ar = if msvc {
        let mut c = Command::new("lib");
        c.envs(&tc.env_overrides)
            .arg("/nologo")
            .arg(format!("/OUT:{}", staged.display()));
        c
    } else {
        let mut c = Command::new("ar");
        c.arg("rcs").arg(&staged);
        c
    };
    run_tool(ar.arg(&obj).arg(rt_obj), "the archiver")?;
    std::fs::copy(&staged, out).map_err(|e| write_error(out, &e))?;
    Ok(())
}

/// The warnings, each written `sorry`'s among them, on standard error; the
/// errors of `path`'s check, if any, then the sorry count, which otherwise
/// ends the report here (tools §7.2).
fn report_warnings(
    ast: Ast,
    path: &Path,
    stdlib_dirs: &[PathBuf],
    lib: bool,
) -> Result<Ast, String> {
    let sorries = sorry_warnings(&ast);
    for w in warning_lines(&ast).iter().chain(&sorries) {
        eprintln!("{w}");
    }
    let total = sorry_total(sorries.len());
    if ast.diagnostics.is_empty() {
        if let Some(t) = total {
            eprintln!("{t}");
        }
        return Ok(ast);
    }
    let files = [path.to_path_buf()];
    let e = crate::cli::error_report(&files, stdlib_dirs, ast, (lib, lib))
        .expect("the failed check has diagnostics");
    Err(match total {
        Some(t) => format!("{e}\n{t}"),
        None => e,
    })
}

/// `build <file> [-o <out>]`, `--lib`, `--header <h>` (tools §7.1).
pub fn build_file(path: &Path, opts: &BuildOptions, stdlib_dirs: &[PathBuf]) -> Result<(), String> {
    crate::cli::set_named(&[path.to_path_buf()]);
    let src = std::fs::read_to_string(path).map_err(|e| read_error(path, &e))?;
    let lib = opts.lib || opts.header.is_some();
    let (_, ast) = check_file(path, stdlib_dirs, lib, lib)?;
    let mut ast = report_warnings(ast, path, stdlib_dirs, lib)?;
    let name = base_name(path);
    let out = opts
        .out
        .map_or_else(|| default_output(path, lib), Path::to_path_buf);
    let to_c = out.extension().is_some_and(|e| e == "c");
    // A release build's C is marked by source file, so that a large one
    // compiles as units in parallel (toolchain/split.rs).
    crate::codegen::UNIT_MARKERS.store(
        opts.release && !lib && !to_c,
        std::sync::atomic::Ordering::Relaxed,
    );
    let (c_text, header) = compile_ast_to_c(path, &src, &mut ast, lib, !to_c)?;
    if let Some(h) = opts.header {
        write_output(h, &header)?;
    }
    if to_c {
        return write_output(&out, &c_text);
    }
    if !lib && !opts.release && !honk_cc_set() && crate::tcc_exe::available() {
        // A development build compiles with the embedded tcc (tcc_exe.rs).
        let rt_obj = runtime_object(toolchain()?)?;
        return crate::tcc_exe::build_exe(&c_text, &rt_obj, &out).map_err(|e| cc_failed(&e));
    }
    let tc = toolchain()?;
    let rt_obj = runtime_object(tc)?;
    if lib {
        return build_archive(tc, &c_text, &rt_obj, &out);
    }
    let scratch = scratch_dir("build")?;
    let c_path = scratch.path().join(format!("{name}.c"));
    let staged = scratch.path().join("out.exe");
    std::fs::write(&c_path, &c_text).map_err(|e| write_error(&c_path, &e))?;
    compile_c_executable(tc, &c_path, Some(&rt_obj), &staged, scratch.path()).map_err(|e| {
        // Its first line names the temporary file; the rest is the output.
        cc_failed(e.split_once('\n').map_or("", |(_, rest)| rest))
    })?;
    std::fs::copy(&staged, &out).map_err(|e| write_error(&out, &e))?;
    Ok(())
}

/// An exit status as a shell reports it: a signal `n` as `128 + n`.
fn status_code(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return 128 + sig;
        }
    }
    status.code().unwrap_or(1)
}

/// `run <file> [-- <args>]`: the program's status once it is built (tools
/// §7.3), its standard streams those of the command.
/// The stack honk0's passes run on: they recurse once per level of a
/// program's nesting, which nothing bounds (stages §6.4). It is reserved,
/// not committed, so a program touches only what its depth uses.
pub const COMPILER_STACK: usize = 1 << 30;

/// `f` on a thread of `COMPILER_STACK` bytes, a panic in it passed on.
pub fn on_compiler_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let t = std::thread::Builder::new()
            .stack_size(COMPILER_STACK)
            .spawn_scoped(s, f)
            .expect("cannot start the compiler's thread");
        t.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

/// Compiles on the compiler's stack; the program then runs on the caller's
/// thread, whose native stack it is given.
pub fn run_file(path: &Path, args: &[String], stdlib_dirs: &[PathBuf]) -> Result<i32, String> {
    crate::cli::set_named(&[path.to_path_buf()]);
    let src = std::fs::read_to_string(path).map_err(|e| read_error(path, &e))?;
    let (c_text, jit_text) = on_compiler_stack(|| {
        let (_, ast) = check_file(path, stdlib_dirs, false, false)?;
        let mut ast = report_warnings(ast, path, stdlib_dirs, false)?;
        compile_ast_for_exec(path, &src, &mut ast)
            .map_err(|e| first_error(&ast).unwrap_or_else(|| plain_error(&e, "")))
    })?;
    if let Some(jit_c) = jit_text {
        return run_jit(&jit_c, path, args).map_err(|e| plain_error(&e, ""));
    }
    let tc = toolchain()?;
    let rt_obj = runtime_object(tc)?;
    let key = format!("{}|{}|{c_text}", tc.id, runtime_version());
    let run_dir = cache_root().join("run").join(fnv1a_hex16(key.as_bytes()));
    let exe_path = crate::toolchain::build_single(tc, &c_text, &rt_obj, &run_dir)
        .map_err(|e| cc_failed(&e))?;
    let status = Command::new(&exe_path)
        .args(args)
        .status()
        .map_err(|e| plain_error(&format!("cannot run the program: {}", e.kind()), ""))?;
    Ok(status_code(status))
}
