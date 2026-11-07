//! Executables built by the embedded libtcc rather than the host C compiler:
//! the generated C and the cached runtime object, linked against the
//! system's C library. tcc compiles honk0's output two orders of magnitude
//! faster than an optimizing compiler, so `build` uses it unless asked for a
//! release build. Linux only; elsewhere `build` uses the host compiler.

use std::ffi::{CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};

#[repr(C)]
struct TCCState {
    _private: [u8; 0],
}

type TCCErrorFunc = unsafe extern "C" fn(opaque: *mut c_void, msg: *const c_char);

const TCC_OUTPUT_EXE: c_int = 2;

unsafe extern "C" {
    fn tcc_new() -> *mut TCCState;
    fn tcc_delete(s: *mut TCCState);
    fn tcc_set_lib_path(s: *mut TCCState, path: *const c_char);
    fn tcc_set_error_func(s: *mut TCCState, error_opaque: *mut c_void, error_func: TCCErrorFunc);
    fn tcc_set_options(s: *mut TCCState, str: *const c_char) -> c_int;
    fn tcc_add_sysinclude_path(s: *mut TCCState, pathname: *const c_char) -> c_int;
    fn tcc_add_library_path(s: *mut TCCState, pathname: *const c_char) -> c_int;
    fn tcc_add_library(s: *mut TCCState, libraryname: *const c_char) -> c_int;
    fn tcc_set_output_type(s: *mut TCCState, output_type: c_int) -> c_int;
    fn tcc_compile_string(s: *mut TCCState, buf: *const c_char) -> c_int;
    fn tcc_add_file(s: *mut TCCState, filename: *const c_char) -> c_int;
    fn tcc_output_file(s: *mut TCCState, filename: *const c_char) -> c_int;
}

unsafe extern "C" fn diag_cb(opaque: *mut c_void, msg: *const c_char) {
    unsafe {
        let out = &mut *(opaque as *mut String);
        out.push_str(&std::ffi::CStr::from_ptr(msg).to_string_lossy());
        out.push('\n');
    }
}

/// The directory holding the system's `crt1.o`, `crti.o` and `crtn.o`.
fn crt_dir() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let multiarch = format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH);
    [multiarch.as_str(), "/usr/lib64", "/usr/lib"]
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join("crt1.o").is_file() && d.join("crti.o").is_file())
}

/// Whether this host can build executables with libtcc.
pub fn available() -> bool {
    crt_dir().is_some()
}

fn cstr(s: impl AsRef<str>) -> Result<CString, String> {
    CString::new(s.as_ref()).map_err(|_| "path contains a NUL byte".to_string())
}

fn path_str(p: &Path) -> Result<CString, String> {
    cstr(p.to_string_lossy())
}

/// Compiles `csrc` and links it with `rt_obj` into the executable `exe`.
pub fn build_exe(csrc: &str, rt_obj: &Path, exe: &Path) -> Result<(), String> {
    let crt = crt_dir().ok_or("libtcc: no system C runtime (crt1.o) found")?;
    let libpath = crate::jit::jit_lib_path();
    let c_libpath = cstr(&libpath)?;
    let c_tcc_inc = cstr(format!("{libpath}/include"))?;
    let c_support = cstr(format!("{libpath}/libtcc1.a"))?;
    let multiarch_inc = format!("/usr/include/{}-linux-gnu", std::env::consts::ARCH);
    let c_src = CString::new(csrc).map_err(|_| "generated C contains a NUL byte".to_string())?;
    let c_out = path_str(exe)?;
    let mut diags = String::new();
    unsafe {
        let s = tcc_new();
        if s.is_null() {
            return Err("libtcc: out of memory".into());
        }
        let fail = |what: &str, diags: &str| -> String {
            tcc_delete(s);
            format!("libtcc: {what}\n{}", diags.trim_end())
        };
        tcc_set_error_func(s, (&mut diags as *mut String).cast(), diag_cb);
        tcc_set_lib_path(s, c_libpath.as_ptr());
        tcc_set_options(s, c"-nostdlib -w".as_ptr());
        tcc_add_sysinclude_path(s, c_tcc_inc.as_ptr());
        tcc_add_sysinclude_path(s, c"/usr/include".as_ptr());
        let c_ma = cstr(&multiarch_inc)?;
        tcc_add_sysinclude_path(s, c_ma.as_ptr());
        let c_crt = path_str(&crt)?;
        tcc_add_library_path(s, c_crt.as_ptr());
        if tcc_set_output_type(s, TCC_OUTPUT_EXE) < 0 {
            return Err(fail("cannot target an executable", &diags));
        }
        for f in ["crt1.o", "crti.o"] {
            let p = path_str(&crt.join(f))?;
            if tcc_add_file(s, p.as_ptr()) < 0 {
                return Err(fail(&format!("cannot load {f}"), &diags));
            }
        }
        if tcc_compile_string(s, c_src.as_ptr()) < 0 {
            return Err(fail("compiling the generated C failed", &diags));
        }
        let c_rt = path_str(rt_obj)?;
        if tcc_add_file(s, c_rt.as_ptr()) < 0 {
            return Err(fail("loading the runtime object failed", &diags));
        }
        for lib in [c"m", c"pthread", c"dl", c"c"] {
            if tcc_add_library(s, lib.as_ptr()) < 0 {
                return Err(fail("linking a system library failed", &diags));
            }
        }
        if tcc_add_file(s, c_support.as_ptr()) < 0 {
            return Err(fail("loading compiler support failed", &diags));
        }
        let crtn = path_str(&crt.join("crtn.o"))?;
        if tcc_add_file(s, crtn.as_ptr()) < 0 {
            return Err(fail("cannot load crtn.o", &diags));
        }
        if let Some(parent) = exe.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if tcc_output_file(s, c_out.as_ptr()) < 0 {
            return Err(fail("writing the executable failed", &diags));
        }
        tcc_delete(s);
    }
    Ok(())
}
