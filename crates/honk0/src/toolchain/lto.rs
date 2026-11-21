use std::path::Path;
use std::process::Command;

use super::{CC_STRICT, Toolchain};

// GCC can compile a large generated C unit to LTO bytecode, optimize its
// functions in parallel, then materialize ordinary machine code before the
// final link. Small programs, explicit compiler selections and toolchains
// without this capability keep the original single-command path above.
pub(super) fn compile_large_c_parallel(
    tc: &Toolchain,
    c_path: &Path,
    rt_obj: Option<&Path>,
    exe_path: &Path,
    build_dir: &Path,
) -> bool {
    if tc.style != "cc"
        || std::env::var_os("HONK_CC").is_some()
        || std::fs::metadata(c_path).map_or(true, |m| m.len() < 16 * 1024 * 1024)
    {
        return false;
    }
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
    if jobs < 2 {
        return false;
    }
    let gcc_file = |query: &str| {
        let out = Command::new(&tc.cc)
            .envs(&tc.env_overrides)
            .arg(query)
            .output()
            .ok()?;
        let path = String::from_utf8(out.stdout).ok()?;
        let path = Path::new(path.trim());
        (out.status.success() && path.is_absolute() && path.is_file()).then_some(())
    };
    if gcc_file("-print-prog-name=lto1").is_none()
        || gcc_file("-print-file-name=liblto_plugin.so").is_none()
    {
        return false;
    }

    let lto_flag = format!("-flto={jobs}");
    let bitcode = build_dir.join("program.lto.o");
    let native = build_dir.join("program.native.o");
    let built = (|| {
        let mut compile = Command::new(&tc.cc);
        compile.envs(&tc.env_overrides);
        compile.args(CC_STRICT).arg("-O1").arg(&lto_flag);
        #[cfg(not(windows))]
        compile.arg("-pthread");
        if !compile
            .arg("-c")
            .arg(c_path)
            .arg("-o")
            .arg(&bitcode)
            .output()
            .ok()?
            .status
            .success()
        {
            return None;
        }

        let mut materialize = Command::new(&tc.cc);
        materialize.envs(&tc.env_overrides);
        materialize.args(CC_STRICT).arg("-O1").arg(&lto_flag);
        #[cfg(not(windows))]
        materialize.arg("-pthread");
        if !materialize
            .args(["-r", "-flinker-output=nolto-rel"])
            .arg(&bitcode)
            .arg("-o")
            .arg(&native)
            .output()
            .ok()?
            .status
            .success()
        {
            return None;
        }

        let mut link = Command::new(&tc.cc);
        link.envs(&tc.env_overrides);
        link.args(CC_STRICT).arg("-O1").arg(&native);
        if let Some(rt) = rt_obj {
            link.arg(rt);
        }
        link.arg("-o").arg(exe_path);
        #[cfg(not(windows))]
        {
            link.args(["-lm", "-pthread"]);
            #[cfg(target_os = "linux")]
            link.arg("-ldl");
        }
        link.output().ok()?.status.success().then_some(())
    })()
    .is_some();
    let _ = std::fs::remove_file(bitcode);
    let _ = std::fs::remove_file(native);
    built
}
