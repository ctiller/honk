use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser as ClapParser, Subcommand};
use honk0::loader::stdlib_dirs;
use honk0::runner::{check_file_parse, run_parse_suite};

#[derive(ClapParser)]
#[command(name = "honk0", version = honk0::VERSION, about = "Honk bootstrap compiler")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Typecheck (or parse with --parse) without codegen
    Check {
        /// Only run the lexer and parser
        #[arg(long)]
        parse: bool,
        /// Optional stdlib directory override
        #[arg(long)]
        stdlib: Option<String>,
        /// Input .honk file
        file: PathBuf,
    },
    /// Run the language acceptance test suite
    Test {
        /// Only verify the parse phase across the test suite and stdlib
        #[arg(long)]
        parse: bool,
        /// Optional stdlib directory override
        #[arg(long)]
        stdlib: Option<String>,
        /// Repository root directory (defaults to current working directory)
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Print compiler version
    Version,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));

    match cli.command {
        Commands::Version => {
            println!("honk0 {}", honk0::VERSION);
            ExitCode::SUCCESS
        }
        Commands::Check {
            parse,
            stdlib,
            file,
        } => {
            if !parse {
                eprintln!(
                    "honk0: typecheck phase not yet implemented (pass --parse to run parser check)"
                );
                return ExitCode::from(1);
            }
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            match check_file_parse(&file, &dirs) {
                Ok((_, ast)) => {
                    if ast.diagnostics.is_empty() {
                        ExitCode::SUCCESS
                    } else {
                        for d in &ast.diagnostics {
                            let fname = ast
                                .sources
                                .get(d.file_idx)
                                .map(|(n, _)| n.as_str())
                                .unwrap_or("<input>");
                            eprintln!("{}:{}:{}: error: {}", fname, d.line, d.col, d.message);
                        }
                        ExitCode::from(1)
                    }
                }
                Err(e) => {
                    eprintln!("honk0: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Commands::Test {
            parse,
            stdlib,
            root,
        } => {
            if !parse {
                eprintln!(
                    "honk0: full execution suite not yet implemented (pass --parse to run parse suite)"
                );
                return ExitCode::from(1);
            }
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            match run_parse_suite(&root, &dirs) {
                Ok((total, rejected)) => {
                    println!(
                        "honk0 test --parse: {total} files verified ({rejected} parse-rejection tests matched)"
                    );
                    ExitCode::SUCCESS
                }
                Err(failures) => {
                    for f in &failures {
                        eprintln!("FAIL: {f}");
                    }
                    eprintln!("honk0 test --parse: {} failure(s)", failures.len());
                    ExitCode::from(1)
                }
            }
        }
    }
}
