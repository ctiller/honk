use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[repr(C)]
struct TCCState {
    _private: [u8; 0],
}

#[repr(C)]
struct GooseJitSymbol {
    name: *const c_char,
    address: *const c_void,
}

type TCCErrorFunc = unsafe extern "C" fn(opaque: *mut c_void, msg: *const c_char);
type EntryFn = unsafe extern "C" fn(argc: c_int, argv: *mut *mut c_char) -> c_int;
type CleanupFn = unsafe extern "C" fn();

const TCC_OUTPUT_MEMORY: c_int = 1;

unsafe extern "C" {
    fn tcc_new() -> *mut TCCState;
    fn tcc_delete(s: *mut TCCState);
    fn tcc_set_lib_path(s: *mut TCCState, path: *const c_char);
    fn tcc_set_error_func(s: *mut TCCState, error_opaque: *mut c_void, error_func: TCCErrorFunc);
    fn tcc_set_options(s: *mut TCCState, str: *const c_char) -> c_int;
    fn tcc_add_sysinclude_path(s: *mut TCCState, pathname: *const c_char) -> c_int;
    fn tcc_set_output_type(s: *mut TCCState, output_type: c_int) -> c_int;
    fn tcc_add_symbol(s: *mut TCCState, name: *const c_char, val: *const c_void) -> c_int;
    fn tcc_compile_string(s: *mut TCCState, buf: *const c_char) -> c_int;
    fn tcc_add_file(s: *mut TCCState, filename: *const c_char) -> c_int;
    fn tcc_relocate(s: *mut TCCState) -> c_int;
    fn tcc_get_symbol(s: *mut TCCState, name: *const c_char) -> *mut c_void;

    fn goose_jit_symbols() -> *const GooseJitSymbol;
    fn goose_jit_run(
        entry: EntryFn,
        cleanup: CleanupFn,
        argc: c_int,
        argv: *mut *mut c_char,
        resource_dir: *const c_char,
    ) -> c_int;
}

unsafe extern "C" fn jit_diag_cb(opaque: *mut c_void, msg: *const c_char) {
    if opaque.is_null() || msg.is_null() {
        return;
    }
    let diags = unsafe { &mut *(opaque as *mut String) };
    let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    diags.push_str(&text);
    diags.push('\n');
}

pub fn jit_lib_path() -> String {
    if let Ok(env_path) = std::env::var("HONK_TCCLIB")
        && !env_path.is_empty()
    {
        return env_path;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside = dir.join("tcclib");
        if beside.join("include/tccdefs.h").is_file() {
            return beside.to_string_lossy().replace('\\', "/");
        }
    }
    env!("HONK_TCC_LIB_PATH").replace('\\', "/")
}

pub fn run_jit(csrc: &str, prog_path: &Path, prog_args: &[String]) -> Result<i32, String> {
    run_jit_entry(csrc, prog_path, prog_args, "main", &mut |_| {})
}

/// Evaluates a program's global initializers at compile time (language
/// §11.1) through its `gs_eval_globals_entry`: the global (its declaration's
/// node id) whose initializer failed, the message, and the failed check's
/// kind (0 for an abort); None when every initializer completed.
pub struct GlobalFailure {
    pub global: usize,
    pub message: String,
    pub kind: i64,
    pub site: i64,
}

pub fn eval_globals(csrc: &str, prog_path: &Path) -> Result<Option<GlobalFailure>, String> {
    let mut found = None;
    let code = run_jit_entry(
        csrc,
        prog_path,
        &[],
        "gs_eval_globals_entry",
        &mut |s| unsafe {
            let msg = CString::new("gs_eval_message").unwrap();
            let kind = CString::new("gs_eval_failed_kind").unwrap();
            let site = CString::new("gs_eval_failed_site").unwrap();
            let (m, k, at) = (
                tcc_get_symbol(s, msg.as_ptr()),
                tcc_get_symbol(s, kind.as_ptr()),
                tcc_get_symbol(s, site.as_ptr()),
            );
            if !m.is_null() && !k.is_null() && !at.is_null() {
                let text = CStr::from_ptr(m as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                found = Some((text, *(k as *const i64), *(at as *const i64)));
            }
        },
    )?;
    Ok(found
        .filter(|_| code >= 0)
        .map(|(message, kind, site)| GlobalFailure {
            global: code as usize,
            message,
            kind,
            site,
        }))
}

/// The values of the `n` globals embed_file paths name, after running the
/// program's initialization alone (`gs_eval_paths_entry`); None when an
/// initializer failed.
pub fn eval_paths(csrc: &str, prog_path: &Path, n: usize) -> Result<Option<Vec<Vec<u8>>>, String> {
    let mut found = Vec::new();
    let code = run_jit_entry(
        csrc,
        prog_path,
        &[],
        "gs_eval_paths_entry",
        &mut |s| unsafe {
            let data = CString::new("gs_eval_path_data").unwrap();
            let len = CString::new("gs_eval_path_len").unwrap();
            let (d, l) = (
                tcc_get_symbol(s, data.as_ptr()) as *const *const u8,
                tcc_get_symbol(s, len.as_ptr()) as *const i64,
            );
            if d.is_null() || l.is_null() {
                return;
            }
            for i in 0..n {
                let (p, k) = (*d.add(i), *l.add(i));
                let bytes = if p.is_null() || k <= 0 {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(p, k as usize).to_vec()
                };
                found.push(bytes);
            }
        },
    )?;
    Ok((code == 0 && found.len() == n).then_some(found))
}

fn run_jit_entry(
    csrc: &str,
    prog_path: &Path,
    prog_args: &[String],
    entry_name: &str,
    post: &mut dyn FnMut(*mut TCCState),
) -> Result<i32, String> {
    let libpath = jit_lib_path();
    let c_libpath = CString::new(libpath.as_str()).map_err(|e| e.to_string())?;
    let c_opts = CString::new("-nostdinc -nostdlib -Wl,-nostdlib").unwrap();
    let c_goose_inc =
        CString::new(format!("{libpath}/goose/include")).map_err(|e| e.to_string())?;
    let c_inc = CString::new(format!("{libpath}/include")).map_err(|e| e.to_string())?;
    let support_rel = if cfg!(windows) {
        format!("{libpath}/lib/libtcc1.a")
    } else {
        format!("{libpath}/libtcc1.a")
    };
    let c_support = CString::new(support_rel).map_err(|e| e.to_string())?;
    let c_src = CString::new(csrc).map_err(|_| "generated C contains NUL byte".to_string())?;
    let c_main = CString::new(entry_name).unwrap();
    let c_cleanup = CString::new("gs_jit_cleanup").unwrap();

    let abs_prog = std::fs::canonicalize(prog_path).unwrap_or_else(|_| prog_path.to_path_buf());
    let mut resource_dir = abs_prog
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy()
        .replace('\\', "/");
    if let Some(stripped) = resource_dir.strip_prefix("//?/") {
        resource_dir = stripped.to_string();
    }
    if !resource_dir.ends_with('/') {
        resource_dir.push('/');
    }
    let c_resource_dir = CString::new(resource_dir).map_err(|e| e.to_string())?;

    let mut argv_bytes: Vec<Vec<u8>> = Vec::with_capacity(prog_args.len() + 1);
    let mut prog_str = prog_path.to_string_lossy().into_owned().into_bytes();
    prog_str.push(0);
    argv_bytes.push(prog_str);
    for a in prog_args {
        let mut b = a.as_bytes().to_vec();
        b.push(0);
        argv_bytes.push(b);
    }
    let mut argv_ptrs: Vec<*mut c_char> = argv_bytes
        .iter_mut()
        .map(|b| b.as_mut_ptr() as *mut c_char)
        .collect();
    let argc = argv_ptrs.len() as c_int;
    argv_ptrs.push(std::ptr::null_mut());

    let mut diags = String::new();
    unsafe {
        let s = tcc_new();
        if s.is_null() {
            return Err("libtcc: out of memory".to_string());
        }
        let diags_ptr = (&mut diags as *mut String).cast::<c_void>();
        tcc_set_error_func(s, diags_ptr, jit_diag_cb);
        tcc_set_lib_path(s, c_libpath.as_ptr());
        tcc_set_options(s, c_opts.as_ptr());
        tcc_add_sysinclude_path(s, c_goose_inc.as_ptr());
        tcc_add_sysinclude_path(s, c_inc.as_ptr());

        let fail = |what: &str, diags: &str| -> String {
            tcc_delete(s);
            if diags.is_empty() {
                format!("libtcc: {what}")
            } else {
                format!("libtcc: {what}\n{}", diags.trim_end())
            }
        };

        if tcc_set_output_type(s, TCC_OUTPUT_MEMORY) < 0 {
            return Err(fail("cannot target memory", &diags));
        }
        let mut sym = goose_jit_symbols();
        while !sym.is_null() && !(*sym).name.is_null() {
            tcc_add_symbol(s, (*sym).name, (*sym).address);
            sym = sym.add(1);
        }
        if tcc_compile_string(s, c_src.as_ptr()) < 0 {
            return Err(fail("compiling the generated C failed", &diags));
        }
        if tcc_add_file(s, c_support.as_ptr()) < 0 {
            return Err(fail("loading compiler support failed", &diags));
        }
        if tcc_relocate(s) < 0 {
            return Err(fail("relocating the generated C failed", &diags));
        }
        let entry_ptr = tcc_get_symbol(s, c_main.as_ptr());
        let cleanup_ptr = tcc_get_symbol(s, c_cleanup.as_ptr());
        if entry_ptr.is_null() || cleanup_ptr.is_null() {
            return Err(fail("cannot find the program entry points", &diags));
        }
        let entry: EntryFn = std::mem::transmute(entry_ptr);
        let cleanup: CleanupFn = std::mem::transmute(cleanup_ptr);
        let code = goose_jit_run(
            entry,
            cleanup,
            argc,
            argv_ptrs.as_mut_ptr(),
            c_resource_dir.as_ptr(),
        );
        post(s);
        tcc_delete(s);
        Ok(code)
    }
}

pub fn run_jit_worker(manifest_path: &Path, start_idx: usize) -> i32 {
    let Ok(manifest) = std::fs::read_to_string(manifest_path) else {
        return 2;
    };
    let entries: Vec<(&str, &str)> = manifest
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .collect();
    for (k, &(c_file, prog_file)) in entries.iter().enumerate().skip(start_idx) {
        let start_mark = format!("\n==== honk0-jit-start {k}\n");
        let _ = std::io::stdout().write_all(start_mark.as_bytes());
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().write_all(start_mark.as_bytes());
        let _ = std::io::stderr().flush();

        let code = match std::fs::read_to_string(c_file) {
            Ok(c_src) => match run_jit(&c_src, Path::new(prog_file), &[]) {
                Ok(c) => c,
                Err(e) => {
                    let _ = writeln!(std::io::stderr(), "{e}");
                    126
                }
            },
            Err(e) => {
                let _ = writeln!(std::io::stderr(), "cannot read {c_file}: {e}");
                126
            }
        };

        let done_mark = format!("\n==== honk0-jit-done {k} {code}\n");
        let _ = std::io::stdout().write_all(done_mark.as_bytes());
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().write_all(done_mark.as_bytes());
        let _ = std::io::stderr().flush();
    }
    0
}

#[derive(Default)]
struct PipeState {
    out: Vec<u8>,
    err: Vec<u8>,
    out_eof: bool,
    err_eof: bool,
}

type PipeNotify = Arc<(Mutex<PipeState>, Condvar)>;
pub type JitRunResult = Result<(i32, Vec<u8>, Vec<u8>), String>;

fn spawn_notifying_readers<R1, R2>(
    mut stdout: R1,
    mut stderr: R2,
) -> (
    PipeNotify,
    std::thread::JoinHandle<()>,
    std::thread::JoinHandle<()>,
)
where
    R1: Read + Send + 'static,
    R2: Read + Send + 'static,
{
    let shared = Arc::new((Mutex::new(PipeState::default()), Condvar::new()));
    let s1 = Arc::clone(&shared);
    let h_out = std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) | Err(_) => {
                    let (lock, cvar) = &*s1;
                    if let Ok(mut st) = lock.lock() {
                        st.out_eof = true;
                        cvar.notify_all();
                    }
                    break;
                }
                Ok(n) => {
                    let (lock, cvar) = &*s1;
                    if let Ok(mut st) = lock.lock() {
                        st.out.extend_from_slice(&chunk[..n]);
                        cvar.notify_all();
                    }
                }
            }
        }
    });
    let s2 = Arc::clone(&shared);
    let h_err = std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => {
                    let (lock, cvar) = &*s2;
                    if let Ok(mut st) = lock.lock() {
                        st.err_eof = true;
                        cvar.notify_all();
                    }
                    break;
                }
                Ok(n) => {
                    let (lock, cvar) = &*s2;
                    if let Ok(mut st) = lock.lock() {
                        st.err.extend_from_slice(&chunk[..n]);
                        cvar.notify_all();
                    }
                }
            }
        }
    });
    (shared, h_out, h_err)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_completed_segment(buf: &[u8], k: usize) -> Option<(i32, Vec<u8>)> {
    let start_mark = format!("\n==== honk0-jit-start {k}\n");
    let done_prefix = format!("\n==== honk0-jit-done {k} ");
    let s_pos = find_subslice(buf, start_mark.as_bytes())?;
    let content_start = s_pos + start_mark.len();
    let d_rel = find_subslice(&buf[content_start..], done_prefix.as_bytes())?;
    let d_pos = content_start + d_rel;
    let code_start = d_pos + done_prefix.len();
    let nl_rel = buf[code_start..].iter().position(|&b| b == b'\n')?;
    let code_str = std::str::from_utf8(&buf[code_start..code_start + nl_rel]).ok()?;
    let code: i32 = code_str.trim().parse().ok()?;
    Some((code, buf[content_start..d_pos].to_vec()))
}

fn extract_partial_segment(buf: &[u8], k: usize) -> Vec<u8> {
    let start_mark = format!("\n==== honk0-jit-start {k}\n");
    if let Some(s_pos) = find_subslice(buf, start_mark.as_bytes()) {
        buf[s_pos + start_mark.len()..].to_vec()
    } else {
        Vec::new()
    }
}

pub fn run_command_bounded(
    cmd: &mut Command,
    label: &str,
    timeout: Duration,
) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    run_command_with_input(cmd, label, timeout, &[])
}

/// As run_command_bounded, with `input` as the command's standard input.
pub fn run_command_with_input(
    cmd: &mut Command,
    label: &str,
    timeout: Duration,
    input: &[u8],
) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    let stdin = if input.is_empty() {
        Stdio::null()
    } else {
        Stdio::piped()
    };
    cmd.stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("{label}: failed to spawn: {e}"))?;
    if let Some(mut w) = child.stdin.take() {
        let bytes = input.to_vec();
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = w.write_all(&bytes);
        });
    }
    let (shared, out_h, err_h) =
        spawn_notifying_readers(child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (lock, cvar) = &*shared;
    let guard = lock.lock().unwrap();
    let (mut guard, timeout_res) = cvar
        .wait_timeout_while(guard, timeout, |st| !(st.out_eof && st.err_eof))
        .unwrap();
    if timeout_res.timed_out() {
        drop(guard);
        let _ = child.kill();
        let _ = child.wait();
        let _ = out_h.join();
        let _ = err_h.join();
        return Err(format!(
            "{label}: test stuck (timed out after {:.0}s)",
            timeout.as_secs_f64()
        ));
    }
    let out = std::mem::take(&mut guard.out);
    let err = std::mem::take(&mut guard.err);
    drop(guard);
    let status: ExitStatus = child
        .wait()
        .map_err(|e| format!("{label}: wait error: {e}"))?;
    let _ = out_h.join();
    let _ = err_h.join();
    Ok((status.code().unwrap_or(1), out, err))
}

pub fn execute_jit_shard(
    shard_id: usize,
    items: &[(String, PathBuf, String, Duration)],
    run_dir: &Path,
    cwd: &Path,
) -> Vec<JitRunResult> {
    let shard_dir = run_dir.join("jit-shards").join(format!("s{shard_id}"));
    let _ = std::fs::create_dir_all(&shard_dir);
    let mut manifest = String::new();
    for (k, (_, prog_path, c_src, _)) in items.iter().enumerate() {
        let c_path = shard_dir.join(format!("job_{k}.c"));
        if let Err(e) = std::fs::write(&c_path, c_src) {
            return items
                .iter()
                .map(|(lbl, _, _, _)| Err(format!("{lbl}: cannot write JIT C: {e}")))
                .collect();
        }
        manifest.push_str(&format!("{}\t{}\n", c_path.display(), prog_path.display()));
    }
    let manifest_path = shard_dir.join("manifest.txt");
    if let Err(e) = std::fs::write(&manifest_path, &manifest) {
        return items
            .iter()
            .map(|(lbl, _, _, _)| Err(format!("{lbl}: cannot write manifest: {e}")))
            .collect();
    }

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            return items
                .iter()
                .map(|(lbl, _, _, _)| Err(format!("{lbl}: cannot locate honk0 binary: {e}")))
                .collect();
        }
    };

    let mut results: Vec<Option<JitRunResult>> = (0..items.len()).map(|_| None).collect();
    let mut next_idx = 0usize;

    while next_idx < items.len() {
        let mut child = match Command::new(&exe)
            .arg("jit-worker")
            .arg(&manifest_path)
            .arg(next_idx.to_string())
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                for slot in &mut results[next_idx..] {
                    *slot = Some(Err(format!("failed to spawn jit-worker: {e}")));
                }
                break;
            }
        };

        let (shared, out_h, err_h) =
            spawn_notifying_readers(child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let (lock, cvar) = &*shared;
        let mut deadline = Instant::now() + items[next_idx].3;

        loop {
            let guard = lock.lock().unwrap();
            loop {
                if next_idx >= items.len() {
                    break;
                }
                let out_seg = extract_completed_segment(&guard.out, next_idx);
                let err_seg = extract_completed_segment(&guard.err, next_idx);
                if let (Some((code, out_bytes)), Some((_, err_bytes))) = (out_seg, err_seg) {
                    results[next_idx] = Some(Ok((code, out_bytes, err_bytes)));
                    next_idx += 1;
                    if next_idx < items.len() {
                        deadline = Instant::now() + items[next_idx].3;
                    }
                } else {
                    break;
                }
            }

            if next_idx >= items.len() {
                drop(guard);
                let _ = child.wait();
                let _ = out_h.join();
                let _ = err_h.join();
                break;
            }

            if guard.out_eof && guard.err_eof {
                let out_bytes = extract_partial_segment(&guard.out, next_idx);
                let err_bytes = extract_partial_segment(&guard.err, next_idx);
                drop(guard);
                let status = child.wait().ok();
                let _ = out_h.join();
                let _ = err_h.join();
                let code = status.and_then(|s| s.code()).unwrap_or(1);
                results[next_idx] = Some(Ok((code, out_bytes, err_bytes)));
                next_idx += 1;
                break;
            }

            let now = Instant::now();
            if now >= deadline {
                drop(guard);
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_h.join();
                let _ = err_h.join();
                let (lbl, _, _, timeout) = &items[next_idx];
                results[next_idx] = Some(Err(format!(
                    "{lbl}: test stuck (timed out after {:.0}s)",
                    timeout.as_secs_f64()
                )));
                next_idx += 1;
                break;
            }

            let (new_guard, _) = cvar.wait_timeout(guard, deadline - now).unwrap();
            drop(new_guard);
        }
    }

    results
        .into_iter()
        .enumerate()
        .map(|(i, r)| r.unwrap_or_else(|| Err(format!("{}: did not run", items[i].0))))
        .collect()
}
