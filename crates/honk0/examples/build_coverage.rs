//! Experimental instrumented build; ordinary compiler commands are unchanged.
//! Usage: build_coverage INPUT OUTPUT.c STDLIB
use std::path::PathBuf;

use honk0::codegen::{CodeGen, coverage::SourceCoverage};
use honk0::runner::{check_file, check_files_parse};
use honk0::runtime::{runtime_file_text, runtime_object_source};
use honk0::toolchain::{assemble_c, assemble_jit_c, extract_runtime_defines, stack_config_of};

fn main() -> Result<(), String> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [input, output, stdlib] = args.as_slice() else {
        return Err("usage: build_coverage INPUT OUTPUT.c STDLIB".into());
    };
    let (_, parsed) = check_files_parse(std::slice::from_ref(input), std::slice::from_ref(stdlib))?;
    if let Some(error) = honk0::cli::first_error(&parsed) {
        return Err(error);
    }
    let coverage = SourceCoverage::inventory(&parsed);
    drop(parsed);
    let (_, mut ast) = check_file(input, std::slice::from_ref(stdlib), false, false)?;
    if let Some(error) = honk0::cli::first_error(&ast) {
        return Err(error);
    }
    let source = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
    let defines = extract_runtime_defines(&source);
    let config = stack_config_of(&defines);
    let mut cg = CodeGen::new(&mut ast, false, false, config.maxstacks);
    cg.coverage = Some(coverage);
    cg.run(&runtime_file_text("runtime_ext.h"));
    if let Some(error) = honk0::cli::first_error(cg.ast) {
        return Err(error);
    }
    let c = assemble_c(&input.to_string_lossy(), &cg, &defines, true);
    std::fs::write(output, c).map_err(|e| e.to_string())?;
    std::fs::write(output.with_extension("runtime.c"), runtime_object_source())
        .map_err(|e| e.to_string())?;
    std::fs::write(
        output.with_extension("jit.c"),
        assemble_jit_c(&input.to_string_lossy(), &cg, &defines),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        output.with_extension("coverage.json"),
        cg.coverage.as_ref().unwrap().manifest(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
