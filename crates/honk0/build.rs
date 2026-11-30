use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct MsvcEnv {
    cl: PathBuf,
    lib: PathBuf,
    vars: Vec<(String, String)>,
}

fn find_msvc(tcc_build: &Path) -> MsvcEnv {
    let pf86 = env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = Path::new(&pf86)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    let out = Command::new(&vswhere)
        .args(["-latest", "-prerelease", "-property", "installationPath"])
        .output()
        .expect("failed to run vswhere.exe");
    let root_str = String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| !l.trim().is_empty())
        .expect("Visual Studio not found")
        .trim()
        .to_string();
    let vcvars = Path::new(&root_str)
        .join("VC")
        .join("Auxiliary")
        .join("Build")
        .join("vcvars64.bat");
    let bat = tcc_build.join("vcvars64-probe.bat");
    let bat_body = format!(
        "@echo off\r\ncall \"{}\" >nul 2>&1\r\nset\r\n",
        vcvars.display()
    );
    fs::write(&bat, bat_body).expect("failed to write vcvars64-probe.bat");
    let env_out = Command::new("cmd.exe")
        .arg("/c")
        .arg(&bat)
        .output()
        .expect("failed to run vcvars64.bat");
    let mut vars = Vec::new();
    let mut path_val = String::new();
    for line in String::from_utf8_lossy(&env_out.stdout).lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.eq_ignore_ascii_case("PATH") {
                path_val = v.to_string();
            }
            vars.push((k.to_string(), v.to_string()));
        }
    }
    let mut cl = None;
    let mut lib = None;
    for dir in path_val.split(';') {
        if dir.is_empty() {
            continue;
        }
        let p = Path::new(dir);
        if cl.is_none() && p.join("cl.exe").is_file() {
            cl = Some(p.join("cl.exe"));
        }
        if lib.is_none() && p.join("lib.exe").is_file() {
            lib = Some(p.join("lib.exe"));
        }
    }
    MsvcEnv {
        cl: cl.expect("cl.exe not found in vcvars64 PATH"),
        lib: lib.expect("lib.exe not found in vcvars64 PATH"),
        vars,
    }
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("failed to create dir");
    for entry in fs::read_dir(src).expect("failed to read dir").flatten() {
        let ty = entry.file_type().expect("file_type");
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst_path);
        } else {
            fs::copy(entry.path(), dst_path).expect("failed to copy file");
        }
    }
}

fn extract_raw_chunk(rs_path: &Path) -> String {
    let text = fs::read_to_string(rs_path).expect("failed to read runtime rs file");
    let start = text.find("r#####\"").expect("missing r#####\"") + 7;
    let end = text.rfind("\"#####").expect("missing \"#####");
    let slice = &text[start..end];
    slice.strip_prefix('\n').unwrap_or(slice).to_string()
}

fn join_chunks(manifest_dir: &Path, files: &[&str]) -> String {
    let mut out = String::new();
    for (i, f) in files.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&extract_raw_chunk(
            &manifest_dir.join("src").join("runtime").join(f),
        ));
    }
    out
}

fn extract_jit_symbols(c_header: &str, out: &mut String) {
    for line in c_header.lines() {
        if let Some(rest) = line.strip_prefix("GS_API ")
            && let Some(paren) = rest.find('(')
        {
            let before = &rest[..paren];
            let name_start = before
                .rfind(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .map(|i| i + 1)
                .unwrap_or(0);
            let sym = &before[name_start..];
            if sym.starts_with("gs_") {
                out.push_str(&format!("GS_JIT_SYMBOL({sym})\n"));
            }
        }
    }
}

fn generate_jit_runtime(manifest_dir: &Path, tcc_build: &Path, tcc_stage: &Path) {
    let rt_dir = tcc_build.join("runtime");
    fs::create_dir_all(&rt_dir).unwrap();
    let runtime_h = join_chunks(manifest_dir, &["header_defs.rs", "header_api.rs"]);
    let runtime_impl_h = join_chunks(
        manifest_dir,
        &[
            "impl_core.rs",
            "impl_io.rs",
            "impl_fmt.rs",
            "native.rs",
            "catch.rs",
            "coverage.rs",
            "exact.rs",
            "exact_real.rs",
        ],
    );
    let runtime_threads_h = join_chunks(manifest_dir, &["threads.rs"]);
    let runtime_ext_h = join_chunks(manifest_dir, &["ext.rs", "catch_ext.rs", "exact_ext.rs"]);
    let runtime_os_h = join_chunks(manifest_dir, &["os_core.rs", "os_net.rs", "os_process.rs"]);

    let c_headers_text = fs::read_to_string(manifest_dir.join("src/runtime/c_headers.rs")).unwrap();
    let jit_c_pos = c_headers_text.find("pub const JIT_C_H").unwrap();
    let jit_c_sub = &c_headers_text[jit_c_pos..];
    let j_start = jit_c_sub.find("r#####\"").unwrap() + 7;
    let j_end = jit_c_sub.rfind("\"#####").unwrap();
    let jit_c_h = jit_c_sub[j_start..j_end]
        .strip_prefix('\n')
        .unwrap_or(&jit_c_sub[j_start..j_end]);

    fs::write(rt_dir.join("runtime.h"), &runtime_h).unwrap();
    fs::write(rt_dir.join("runtime_impl.h"), &runtime_impl_h).unwrap();
    fs::write(rt_dir.join("runtime_threads.h"), &runtime_threads_h).unwrap();
    fs::write(rt_dir.join("runtime_ext.h"), &runtime_ext_h).unwrap();
    fs::write(rt_dir.join("runtime_os.h"), &runtime_os_h).unwrap();

    let goose_inc = tcc_stage.join("goose").join("include");
    fs::create_dir_all(&goose_inc).unwrap();
    for h in ["stdint.h", "string.h", "stdlib.h", "math.h"] {
        fs::write(goose_inc.join(h), jit_c_h).unwrap();
    }

    let mut syms = String::new();
    extract_jit_symbols(&runtime_h, &mut syms);
    extract_jit_symbols(&runtime_ext_h, &mut syms);
    fs::write(tcc_build.join("jit_symbols.inc"), &syms).unwrap();

    let jit_runtime_h = r#"#pragma once
typedef struct {
    const char *name;
    const void *address;
} GooseJitSymbol;
const GooseJitSymbol *goose_jit_symbols(void);
int goose_jit_run(int (*entry)(int, char **), void (*cleanup)(void),
                  int argc, char **argv, const char *resource_dir);
"#;
    fs::write(tcc_build.join("jit_runtime.h"), jit_runtime_h).unwrap();

    let jit_runtime_c = r#"#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#define _DEFAULT_SOURCE 1
#endif
#include "jit_runtime.h"
#include <setjmp.h>
#include <stdlib.h>

static jmp_buf gs_jit_jump;
static int gs_jit_status;
static const char *gs_jit_resource_dir;
static void gs_jit_exit(int code);

#define GS_SEPARATE_RUNTIME 1
#define GS_RUNTIME_OBJECT 1
#define GS_NEED_THREADS 1
#define GS_HOSTED_JIT 1
#define GS_JIT_RESOURCE_DIR gs_jit_resource_dir
#include "runtime/runtime.h"
#include "runtime/runtime_impl.h"
#include "runtime/runtime_threads.h"
#include "runtime/runtime_ext.h"
#include "runtime/runtime_os.h"

static void gs_jit_exit(int code) {
    gs_jit_status = code;
    gs_ncatch = 0;
    gs_onst_longjmp(NULL, &gs_jit_jump);
}

/* Thread-local storage for JIT-compiled code, which libtcc's in-memory
   output cannot give it: slot k of the calling thread, n zeroed bytes, made
   on first use and freed when the thread ends (or the JIT run does). The
   table's entry 0 is its length. */
static GS_TLS void **gs_jit_slots;
static void gs_jit_slots_free(void *p) {
    void **t = (void **)p;
    if (!t) return;
    for (intptr_t k = 1; k < (intptr_t)t[0]; k++) free(t[k]);
    free(t);
}
#ifndef _WIN32
static pthread_key_t gs_jit_slots_key;
static pthread_once_t gs_jit_slots_once = PTHREAD_ONCE_INIT;
static void gs_jit_slots_make(void) {
    if (pthread_key_create(&gs_jit_slots_key, gs_jit_slots_free)) gs_panic("cannot make a thread key");
}
#endif
void *gs_jit_tls_slot(int64_t k, size_t n) {
    intptr_t len = gs_jit_slots ? (intptr_t)gs_jit_slots[0] : 0;
    if (k + 1 >= len) {
        intptr_t m = (k + 2) * 2;
        void **t = (void **)realloc(gs_jit_slots, (size_t)m * sizeof(void *));
        if (!t) gs_panic("out of memory");
        for (intptr_t i = len ? len : 1; i < m; i++) t[i] = NULL;
        t[0] = (void *)m;
        gs_jit_slots = t;
#ifndef _WIN32
        pthread_once(&gs_jit_slots_once, gs_jit_slots_make);
        pthread_setspecific(gs_jit_slots_key, t);
#endif
    }
    if (!gs_jit_slots[k + 1]) {
        gs_jit_slots[k + 1] = calloc(1, n ? n : 1);
        if (!gs_jit_slots[k + 1]) gs_panic("out of memory");
    }
    return gs_jit_slots[k + 1];
}
static void gs_jit_slots_reset(void) {
    gs_jit_slots_free(gs_jit_slots);
    gs_jit_slots = NULL;
#ifndef _WIN32
    pthread_once(&gs_jit_slots_once, gs_jit_slots_make);
    pthread_setspecific(gs_jit_slots_key, NULL);
#endif
}

const GooseJitSymbol *goose_jit_symbols(void) {
    static GooseJitSymbol gs_jit_symbols[512];
    static int ready = 0;
    if (!ready) {
#define GS_JIT_SYMBOL(f) { #f, (const void *)f },
        const GooseJitSymbol tmp[] = {
#include "jit_symbols.inc"
            GS_JIT_SYMBOL(memcpy)
            GS_JIT_SYMBOL(memmove)
            GS_JIT_SYMBOL(memset)
            GS_JIT_SYMBOL(memcmp)
            GS_JIT_SYMBOL(memchr)
            GS_JIT_SYMBOL(strlen)
            GS_JIT_SYMBOL(malloc)
            GS_JIT_SYMBOL(calloc)
            GS_JIT_SYMBOL(realloc)
            GS_JIT_SYMBOL(free)
            GS_JIT_SYMBOL(abs)
            GS_JIT_SYMBOL(_setjmp)
            GS_JIT_SYMBOL(gs_jit_tls_slot)
#define GS_JIT_MATH(fn) GS_JIT_SYMBOL(fn) GS_JIT_SYMBOL(fn##f)
            GS_JIT_MATH(sqrt)
            GS_JIT_MATH(sin)
            GS_JIT_MATH(cos)
            GS_JIT_MATH(tan)
            GS_JIT_MATH(asin)
            GS_JIT_MATH(acos)
            GS_JIT_MATH(atan)
            GS_JIT_MATH(atan2)
            GS_JIT_MATH(exp)
            GS_JIT_MATH(log)
            GS_JIT_MATH(log2)
            GS_JIT_MATH(log10)
            GS_JIT_MATH(pow)
            GS_JIT_MATH(floor)
            GS_JIT_MATH(ceil)
            GS_JIT_MATH(round)
            GS_JIT_MATH(trunc)
            GS_JIT_MATH(fabs)
            GS_JIT_MATH(fmod)
            GS_JIT_MATH(cbrt)
            GS_JIT_MATH(hypot)
            GS_JIT_MATH(exp2)
            GS_JIT_MATH(expm1)
            GS_JIT_MATH(log1p)
            GS_JIT_MATH(sinh)
            GS_JIT_MATH(cosh)
            GS_JIT_MATH(tanh)
            GS_JIT_MATH(copysign)
            GS_JIT_MATH(ldexp)
            GS_JIT_MATH(frexp)
#undef GS_JIT_MATH
            { "exit", (const void *)gs_jit_exit },
            { NULL, NULL }
        };
#undef GS_JIT_SYMBOL
        memcpy(gs_jit_symbols, tmp, sizeof(tmp));
        ready = 1;
    }
    return gs_jit_symbols;
}

int goose_jit_run(int (*entry)(int, char **), void (*cleanup)(void),
                  int argc, char **argv, const char *resource_dir) {
#ifdef _WIN32
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
#endif
    gs_jit_resource_dir = resource_dir;
    gs_thread_cap = INT64_MAX;
    gs_jit_status = 0;
    gs_jit_slots_reset();
    if (!setjmp(gs_jit_jump)) gs_jit_status = entry(argc, argv);
    fflush(NULL);
    gs_rt_release();
    cleanup();
    gs_jit_slots_reset();
    gs_jit_resource_dir = NULL;
    return gs_jit_status;
}
"#;
    fs::write(tcc_build.join("jit_runtime.c"), jit_runtime_c).unwrap();
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let tcc_src = manifest_dir.join("../../third_party/tinycc");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/runtime");
    println!(
        "cargo:rerun-if-changed={}",
        tcc_src.join("libtcc.c").display()
    );

    let tcc_build = out_dir.join("tcc");
    let tcc_stage = out_dir.join("tcclib");
    fs::create_dir_all(&tcc_build).unwrap();
    fs::create_dir_all(&tcc_stage).unwrap();

    let version = fs::read_to_string(tcc_src.join("VERSION"))
        .unwrap_or_else(|_| "0.9.28rc".into())
        .trim()
        .to_string();
    let is_win = cfg!(target_os = "windows");
    let libpaths = if is_win { "{B}/lib" } else { "{B}" };
    let config_h = format!(
        "#define TCC_VERSION \"{version}\"\n\
         #define CONFIG_TCC_PREDEFS 0\n\
         #define CONFIG_TCC_BACKTRACE 0\n\
         #define CONFIG_TCC_BCHECK 0\n\
         #define CONFIG_TCC_SYSINCLUDEPATHS \"{{B}}/include\"\n\
         #define CONFIG_TCC_CRTPREFIX \"{{B}}\"\n\
         #define CONFIG_TCC_LIBPATHS \"{libpaths}\"\n"
    );
    fs::write(tcc_build.join("config.h"), config_h).unwrap();

    generate_jit_runtime(&manifest_dir, &tcc_build, &tcc_stage);

    copy_dir_all(&tcc_src.join("include"), &tcc_stage.join("include"));
    let tcc_libdir = if is_win {
        let ld = tcc_stage.join("lib");
        fs::create_dir_all(&ld).unwrap();
        copy_dir_all(&tcc_src.join("win32/include"), &tcc_stage.join("include"));
        for entry in fs::read_dir(tcc_src.join("win32/lib")).unwrap().flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "def") {
                fs::copy(&p, ld.join(p.file_name().unwrap())).unwrap();
            }
        }
        ld
    } else {
        tcc_stage.clone()
    };

    if is_win {
        let msvc = find_msvc(&tcc_build);
        let libtcc_obj = tcc_build.join("libtcc.obj");
        let jit_rt_obj = tcc_build.join("jit_runtime.obj");
        let tcc_lib = out_dir.join("tcc.lib");
        let tcc_exe = tcc_build.join("tcc.exe");

        let status = Command::new(&msvc.cl)
            .envs(msvc.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .args([
                "/nologo",
                "/O2",
                "/MD",
                "/W0",
                "/DTCC_TARGET_X86_64",
                "/DTCC_TARGET_PE",
                "/DONE_SOURCE=1",
                &format!("/I{}", tcc_build.display()),
                &format!("/I{}", tcc_src.display()),
                "/c",
                &tcc_src.join("libtcc.c").to_string_lossy(),
                &format!("/Fo:{}", libtcc_obj.display()),
            ])
            .status()
            .expect("failed to compile libtcc.c");
        assert!(status.success(), "libtcc.c compilation failed");

        let status = Command::new(&msvc.cl)
            .envs(msvc.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .args([
                "/nologo",
                "/O2",
                "/MD",
                "/W0",
                &format!("/I{}", tcc_build.display()),
                "/c",
                &tcc_build.join("jit_runtime.c").to_string_lossy(),
                &format!("/Fo:{}", jit_rt_obj.display()),
            ])
            .status()
            .expect("failed to compile jit_runtime.c");
        assert!(status.success(), "jit_runtime.c compilation failed");

        let status = Command::new(&msvc.lib)
            .envs(msvc.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .args([
                "/NOLOGO",
                &format!("/OUT:{}", tcc_lib.display()),
                &libtcc_obj.to_string_lossy(),
                &jit_rt_obj.to_string_lossy(),
            ])
            .status()
            .expect("failed to archive tcc.lib");
        assert!(status.success(), "tcc.lib archiving failed");

        let status = Command::new(&msvc.cl)
            .envs(msvc.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .args([
                "/nologo",
                "/O2",
                "/MD",
                "/W0",
                "/DTCC_TARGET_X86_64",
                "/DTCC_TARGET_PE",
                "/DONE_SOURCE=0",
                &format!("/I{}", tcc_build.display()),
                &format!("/I{}", tcc_src.display()),
                &tcc_src.join("tcc.c").to_string_lossy(),
                &libtcc_obj.to_string_lossy(),
                &format!("/Fe:{}", tcc_exe.display()),
                &format!("/Fo:{}\\", tcc_build.display()),
            ])
            .status()
            .expect("failed to build tcc.exe");
        assert!(status.success(), "tcc.exe build failed");

        let obj_dir = tcc_build.join("obj");
        fs::create_dir_all(&obj_dir).unwrap();
        let tcc1_srcs = [
            "lib/libtcc1.c",
            "lib/stdatomic.c",
            "lib/atomic.S",
            "lib/builtin.c",
            "lib/alloca.S",
            "lib/alloca-bt.S",
            "win32/lib/chkstk.S",
            "win32/lib/winex.c",
            "win32/lib/crt1.c",
        ];
        let mut objs = Vec::new();
        for src in tcc1_srcs {
            let stem = Path::new(src).file_stem().unwrap().to_str().unwrap();
            let obj = obj_dir.join(format!("{stem}.o"));
            let status = Command::new(&tcc_exe)
                .args([
                    &format!("-B{}", tcc_stage.display()),
                    "-nostdinc",
                    "-nostdlib",
                    "-Wl,-nostdlib",
                    &format!("-I{}/include", tcc_stage.display()),
                    &format!("-I{}/include/winapi", tcc_stage.display()),
                    &format!("-I{}", tcc_build.display()),
                    &format!("-I{}", tcc_src.display()),
                    "-c",
                    &tcc_src.join(src).to_string_lossy(),
                    "-o",
                    &obj.to_string_lossy(),
                ])
                .status()
                .expect("failed to run tcc.exe for libtcc1");
            assert!(status.success(), "tcc.exe failed on {src}");
            objs.push(obj);
        }
        let libtcc1_a = tcc_libdir.join("libtcc1.a");
        let mut ar_cmd = Command::new(&tcc_exe);
        ar_cmd.args(["-ar", "rcs", &libtcc1_a.to_string_lossy()]);
        for o in &objs {
            ar_cmd.arg(o);
        }
        let status = ar_cmd.status().expect("failed to run tcc -ar");
        assert!(status.success(), "tcc -ar libtcc1.a failed");

        println!("cargo:rustc-link-arg=/STACK:67108864");
    } else {
        let cc = env::var("CC").unwrap_or_else(|_| "cc".into());
        let libtcc_o = tcc_build.join("libtcc.o");
        let jit_rt_o = tcc_build.join("jit_runtime.o");
        let libtcc_a = out_dir.join("libtcc.a");
        let tcc_exe = tcc_build.join("tcc");
        let arch_def = if cfg!(target_arch = "aarch64") {
            "-DTCC_TARGET_ARM64"
        } else {
            "-DTCC_TARGET_X86_64"
        };
        let mut defs = vec![arch_def];
        if cfg!(target_os = "macos") {
            defs.push("-DTCC_TARGET_MACHO");
        }
        let status = Command::new(&cc)
            .args(&defs)
            .args([
                "-O2",
                "-w",
                "-fPIC",
                "-DONE_SOURCE=1",
                &format!("-I{}", tcc_build.display()),
                &format!("-I{}", tcc_src.display()),
                "-c",
                &tcc_src.join("libtcc.c").to_string_lossy(),
                "-o",
                &libtcc_o.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let status = Command::new(&cc)
            .args([
                "-O2",
                "-w",
                "-fPIC",
                "-std=c11",
                &format!("-I{}", tcc_build.display()),
                "-c",
                &tcc_build.join("jit_runtime.c").to_string_lossy(),
                "-o",
                &jit_rt_o.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let status = Command::new("ar")
            .args([
                "rcs",
                &libtcc_a.to_string_lossy(),
                &libtcc_o.to_string_lossy(),
                &jit_rt_o.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let status = Command::new(&cc)
            .args(&defs)
            .args([
                "-O2",
                "-w",
                "-DONE_SOURCE=0",
                &format!("-I{}", tcc_build.display()),
                &format!("-I{}", tcc_src.display()),
                &tcc_src.join("tcc.c").to_string_lossy(),
                &libtcc_o.to_string_lossy(),
                "-lm",
                "-ldl",
                "-o",
                &tcc_exe.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());

        let obj_dir = tcc_build.join("obj");
        fs::create_dir_all(&obj_dir).unwrap();
        let tcc1_srcs: &[&str] = if cfg!(target_arch = "aarch64") {
            &[
                "lib/lib-arm64.c",
                "lib/armflush.c",
                "lib/stdatomic.c",
                "lib/atomic.S",
                "lib/builtin.c",
                "lib/alloca.S",
                "lib/alloca-bt.S",
                "lib/dsohandle.c",
            ]
        } else {
            &[
                "lib/libtcc1.c",
                "lib/stdatomic.c",
                "lib/atomic.S",
                "lib/builtin.c",
                "lib/alloca.S",
                "lib/alloca-bt.S",
                "lib/va_list.c",
                "lib/dsohandle.c",
            ]
        };
        let mut objs = Vec::new();
        for src in tcc1_srcs {
            let stem = Path::new(src).file_stem().unwrap().to_str().unwrap();
            let obj = obj_dir.join(format!("{stem}.o"));
            let status = Command::new(&tcc_exe)
                .args([
                    &format!("-B{}", tcc_stage.display()),
                    "-nostdinc",
                    "-nostdlib",
                    "-Wl,-nostdlib",
                    &format!("-I{}/include", tcc_stage.display()),
                    &format!("-I{}", tcc_build.display()),
                    &format!("-I{}", tcc_src.display()),
                    "-c",
                    &tcc_src.join(src).to_string_lossy(),
                    "-o",
                    &obj.to_string_lossy(),
                ])
                .status()
                .expect("failed to run tcc for libtcc1");
            assert!(status.success(), "tcc failed on {src}");
            objs.push(obj);
        }
        let libtcc1_a = tcc_libdir.join("libtcc1.a");
        let mut ar_cmd = Command::new(&tcc_exe);
        ar_cmd.args(["-ar", "rcs", &libtcc1_a.to_string_lossy()]);
        for o in &objs {
            ar_cmd.arg(o);
        }
        let status = ar_cmd.status().expect("failed to run tcc -ar");
        assert!(status.success(), "tcc -ar libtcc1.a failed");

        println!("cargo:rustc-link-lib=m");
        println!("cargo:rustc-link-lib=dl");
        println!("cargo:rustc-link-lib=pthread");
    }

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=tcc");
    println!("cargo:rustc-env=HONK_TCC_LIB_PATH={}", tcc_stage.display());
}
