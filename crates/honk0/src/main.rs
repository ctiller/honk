use std::env;
use std::process::ExitCode;

fn print_usage() {
    eprintln!(
        "usage: honk0 <command> [options] [file.honk]
commands:
  run <file.honk> [-- args...]    compile and run in-process via JIT
  build <file.honk> [-o <out>]    compile to native executable (or C99 with -o out.c)
  check <file.honk>               typecheck and lower without codegen
  test [filter]                   run the language acceptance test suite
  version                         print compiler version"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("version" | "--version" | "-V") => {
            println!("honk0 {}", honk0::VERSION);
            ExitCode::SUCCESS
        }
        Some("help" | "--help" | "-h") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some(cmd) => {
            eprintln!("honk0: command `{cmd}` not yet implemented");
            ExitCode::from(1)
        }
    }
}
