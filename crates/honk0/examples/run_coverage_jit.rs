//! Run instrumented C through the same libtcc path as acceptance programs.
//! Usage: run_coverage_jit INPUT.jit.c PROGRAM [ARG ...]
//! Compiler process statuses must be in 0..=255; other statuses fail collection.
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(input), Some(program)) = (args.next(), args.next()) else {
        eprintln!("usage: run_coverage_jit INPUT.jit.c PROGRAM [ARG ...]");
        return ExitCode::from(2);
    };
    let program = PathBuf::from(program);
    let args: Vec<String> = args.map(|s| s.to_string_lossy().into_owned()).collect();
    let result = std::fs::read_to_string(input)
        .map_err(|e| e.to_string())
        .and_then(|source| honk0::jit::run_jit(&source, &program, &args));
    match result {
        Ok(code) if (0..=255).contains(&code) => ExitCode::from(code as u8),
        Ok(code) => {
            eprintln!("coverage JIT: status {code} is outside the supported range 0..=255");
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("coverage JIT: {error}");
            ExitCode::from(1)
        }
    }
}
