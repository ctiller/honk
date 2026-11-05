use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser as ClapParser, Subcommand};
use honk0::exec::{build_file, run_file, run_full_suite};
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
    /// Compile a .honk file to a native executable or C source (-o out.c)
    Build {
        /// Output executable or .c file path
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Build as a library with honk_init / honk_exit entrypoints
        #[arg(long)]
        library: bool,
        /// Admit proof obligations without verifying them
        #[arg(long, default_value_t = true)]
        admit: bool,
        /// Optional stdlib directory override
        #[arg(long)]
        stdlib: Option<String>,
        /// Input .honk file
        file: PathBuf,
    },
    /// Compile and run a .honk file
    Run {
        /// Admit proof obligations without verifying them
        #[arg(long, default_value_t = true)]
        admit: bool,
        /// Optional stdlib directory override
        #[arg(long)]
        stdlib: Option<String>,
        /// Input .honk file
        file: PathBuf,
        /// Arguments passed to the compiled program
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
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
        /// Run every program through emitted C99 and the native toolchain instead of the JIT
        #[arg(long)]
        native: bool,
        /// Optional stdlib directory override
        #[arg(long)]
        stdlib: Option<String>,
        /// Repository root directory (defaults to current working directory)
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Print compiler version
    Version,
    #[command(hide = true)]
    JitWorker { manifest: PathBuf, start_idx: usize },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cache_dir = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("target")
        .join("honk0-cache");

    match cli.command {
        Commands::JitWorker {
            manifest,
            start_idx,
        } => {
            let code = honk0::jit::run_jit_worker(&manifest, start_idx);
            ExitCode::from(code.clamp(0, 255) as u8)
        }
        Commands::Version => {
            println!("honk0 {}", honk0::VERSION);
            ExitCode::SUCCESS
        }
        Commands::Build {
            out,
            library,
            admit,
            stdlib,
            file,
        } => {
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            match build_file(&file, out.as_deref(), &dirs, admit, library, &cache_dir) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        Commands::Run {
            admit,
            stdlib,
            file,
            args,
        } => {
            let dirs = stdlib_dirs(stdlib.as_deref(), exe_dir.as_deref());
            match run_file(&file, &args, &dirs, admit, &cache_dir) {
                Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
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
            native,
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
                match run_full_suite(&root, &dirs, admit, native) {
                    Ok((total, rejected, executed)) => {
                        println!(
                            "honk0 test: {total} files verified ({rejected} rejection tests matched, {executed} programs executed)"
                        );
                        ExitCode::SUCCESS
                    }
                    Err(failures) => {
                        for f in &failures {
                            for (i, line) in f.lines().enumerate() {
                                if i == 0 {
                                    eprintln!("FAIL: {line}");
                                } else {
                                    eprintln!("  {line}");
                                }
                            }
                        }
                        eprintln!("honk0 test: {} failure(s)", failures.len());
                        ExitCode::from(1)
                    }
                }
            }
        }
    }
}
