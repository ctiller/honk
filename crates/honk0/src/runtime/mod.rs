pub mod c_headers;
pub mod catch;
pub mod catch_ext;
pub mod coverage;
pub mod exact;
pub mod exact_ext;
pub mod exact_real;
pub mod ext;
pub mod header_api;
pub mod header_defs;
pub mod impl_core;
pub mod impl_fmt;
pub mod impl_io;
pub mod native;
pub mod os_core;
pub mod os_net;
pub mod os_process;
pub mod threads;

fn trim_leading_nl(s: &'static str) -> &'static str {
    s.strip_prefix('\n').unwrap_or(s)
}

pub fn runtime_file_chunks(name: &str) -> &'static [&'static str] {
    match name {
        "runtime.h" => &[header_defs::RUNTIME_H_DEFS, header_api::RUNTIME_H_API],
        "runtime_impl.h" => &[
            impl_core::RUNTIME_IMPL_CORE,
            impl_io::RUNTIME_IMPL_IO,
            impl_fmt::RUNTIME_IMPL_FMT,
            native::RUNTIME_NATIVE,
            catch::RUNTIME_CATCH,
            coverage::RUNTIME_COVERAGE,
            exact::RUNTIME_EXACT,
            exact_real::RUNTIME_EXACT_REAL,
        ],
        "runtime_threads.h" => &[threads::RUNTIME_THREADS],
        "runtime_ext.h" => &[
            ext::RUNTIME_EXT,
            catch_ext::RUNTIME_CATCH_EXT,
            exact_ext::RUNTIME_EXACT_EXT,
        ],
        "runtime_os.h" => &[
            os_core::RUNTIME_OS_CORE,
            os_net::RUNTIME_OS_NET,
            os_process::RUNTIME_OS_PROCESS,
        ],
        "goose.h" => &[c_headers::GOOSE_H],
        "jit_c.h" => &[c_headers::JIT_C_H],
        _ => &[],
    }
}

pub fn runtime_file_text(name: &str) -> String {
    let chunks = runtime_file_chunks(name);
    let mut out = String::new();
    for (i, &c) in chunks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(trim_leading_nl(c));
    }
    out
}

pub fn runtime_sections(names: &[&str]) -> String {
    let mut s = String::new();
    for &name in names {
        let chunks = runtime_file_chunks(name);
        if !chunks.is_empty() {
            s.push_str("/* ==== ");
            s.push_str(name);
            s.push_str(" ==== */\n");
            for (i, &c) in chunks.iter().enumerate() {
                if i > 0 {
                    s.push('\n');
                }
                s.push_str(trim_leading_nl(c));
            }
            s.push('\n');
        }
    }
    s
}

pub fn runtime_version() -> String {
    let all_files = [
        "runtime.h",
        "runtime_impl.h",
        "runtime_threads.h",
        "runtime_ext.h",
        "runtime_os.h",
        "goose.h",
        "jit_c.h",
    ];
    let mut h: u64 = 14695981039346656037u64;
    for name in all_files {
        let chunks = runtime_file_chunks(name);
        for (i, &chunk) in chunks.iter().enumerate() {
            if i > 0 {
                h = (h ^ (b'\n' as u64)).wrapping_mul(1099511628211u64);
            }
            for &b in trim_leading_nl(chunk).as_bytes() {
                h = (h ^ (b as u64)).wrapping_mul(1099511628211u64);
            }
        }
    }
    format!("{:012x}", h >> 16)
}

pub fn runtime_object_source() -> String {
    format!(
        "/* The Honk runtime, written by `honk0 --emit-runtime`. Do not edit. */\n\n\
         #define GS_SEPARATE_RUNTIME 1\n\
         #define GS_RUNTIME_OBJECT 1\n\
         #define GS_NEED_THREADS 1\n\
         #define GS_RUNTIME_VERSION {}\n\n{}",
        runtime_version(),
        runtime_sections(&[
            "runtime.h",
            "runtime_impl.h",
            "runtime_threads.h",
            "runtime_ext.h",
            "runtime_os.h",
        ])
    )
}
