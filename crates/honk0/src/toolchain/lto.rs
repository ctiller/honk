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

/// A program whose C codegen marked by source file (codegen::UNIT_MARKERS)
/// compiled as a unit per file (split.rs) at -O1, the units in parallel,
/// the largest first, then linked. False if the C cannot be split or any
/// step fails (`HONK_CC_SPLIT=0` turns it off); the caller then compiles
/// it as one unit, which reports any compiler diagnostic.
pub(super) fn compile_split(
    tc: &Toolchain,
    c_path: &Path,
    rt_obj: Option<&Path>,
    exe_path: &Path,
    build_dir: &Path,
) -> bool {
    if tc.style != "cc" || std::env::var_os("HONK_CC_SPLIT").is_some_and(|v| v == "0") {
        return false;
    }
    let Ok(src) = std::fs::read(c_path) else {
        return false;
    };
    if src.len() < 4 << 20 {
        return false;
    }
    if !src.windows(11).any(|w| w == b"/* gs_unit ") {
        return false;
    }
    let Some(mut units) = super::split::split_c(&src) else {
        eprintln!("honk0: note: C split skipped (C text cannot be split into units)");
        return false;
    };
    let dir = build_dir.join("units");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    units.sort_by_key(|u| std::cmp::Reverse(u.1.len()));
    let mut objs = Vec::with_capacity(units.len());
    for (name, text) in &units {
        let c = dir.join(name);
        if std::fs::write(&c, text).is_err() {
            return false;
        }
        objs.push((c.clone(), c.with_extension("o")));
    }
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= objs.len() || failed.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    let (c, o) = &objs[i];
                    let mut cc = Command::new(&tc.cc);
                    cc.envs(&tc.env_overrides).args(CC_STRICT).arg("-O1");
                    #[cfg(not(windows))]
                    cc.arg("-pthread");
                    let ok = cc
                        .arg("-c")
                        .arg(c)
                        .arg("-o")
                        .arg(o)
                        .output()
                        .is_ok_and(|r| r.status.success());
                    if !ok {
                        failed.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
    });
    if failed.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!("honk0: note: C split skipped (unit compilation failed)");
        return false;
    }
    let mut link = Command::new(&tc.cc);
    link.envs(&tc.env_overrides).args(CC_STRICT).arg("-O1");
    for (_, o) in &objs {
        link.arg(o);
    }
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
    link.output().is_ok_and(|r| r.status.success())
}
