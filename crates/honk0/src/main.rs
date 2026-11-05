use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser as ClapParser, Subcommand};
use honk0::loader::stdlib_dirs;
use honk0::runner::{check_file, check_file_parse, run_parse_suite, run_typecheck_suite};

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
        /// Admit proof obligations without verifying them
        #[arg(long)]
        admit: bool,
        /// Allow checking a file without main()
        #[arg(long)]
        nomain: bool,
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
        /// Only verify the parse, proof, and typecheck phases across the test suite and stdlib
        #[arg(long)]
        typecheck: bool,
        /// Admit proof obligations without verifying them
        #[arg(long)]
        admit: bool,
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
            admit,
            nomain,
            stdlib,
            file,
        } => {
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            let res = if parse {
                check_file_parse(&file, &dirs)
            } else {
                check_file(&file, &dirs, admit, false, nomain)
            };
            match res {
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
            typecheck,
            admit,
            stdlib,
            root,
        } => {
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            if parse {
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
            } else if typecheck {
                match run_typecheck_suite(&root, &dirs, admit) {
                    Ok((total, rejected)) => {
                        println!(
                            "honk0 test --typecheck: {total} files verified ({rejected} rejection tests matched)"
                        );
                        ExitCode::SUCCESS
                    }
                    Err(failures) => {
                        for f in &failures {
                            eprintln!("FAIL: {f}");
                        }
                        eprintln!("honk0 test --typecheck: {} failure(s)", failures.len());
                        ExitCode::from(1)
                    }
                }
            } else {
                eprintln!(
                    "honk0: full execution suite not yet implemented (pass --parse or --typecheck)"
                );
                ExitCode::from(1)
            }
        }
    }
}
