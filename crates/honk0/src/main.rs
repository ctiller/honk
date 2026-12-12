//! honk0's command line: tools §7.6's subset of §7.1 to §7.3.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser as ClapParser, Subcommand, ValueEnum};
use honk0::cli_build::{BuildOptions, COMPILER_STACK, build_file, on_compiler_stack, run_file};
use honk0::exec::run_full_suite;
use honk0::loader::stdlib_dirs;
use honk0::runner::{run_parse_suite, run_typecheck_suite};

#[derive(Clone, Copy, ValueEnum)]
enum Color {
    Auto,
    Always,
    Never,
}

/// honk0 verifies no pass and has no reference runtime (tools §7.6).
#[derive(Clone, Copy, ValueEnum)]
enum Trust {
    Unverified,
}

#[derive(ClapParser)]
#[command(
    name = "honk0",
    version = honk0::VERSION,
    about = "Honk bootstrap compiler"
)]
struct Cli {
    /// Every proof is assumed (stages §6.2); honk0 always runs this way
    #[arg(long, global = true)]
    admit: bool,
    /// Unverified passes may run; honk0 always runs this way
    #[arg(long, global = true, value_enum, value_name = "trust")]
    trust: Option<Trust>,
    /// The standard library to resolve against
    #[arg(long, global = true, value_name = "dir")]
    stdlib: Option<String>,
    /// The native-stack budget in bytes global initializers run under
    #[arg(long, global = true, value_name = "bytes", default_value_t = 8 << 20,
          value_parser = clap::value_parser!(u64).range(1..=1 << 46))]
    init_stack: u64,
    /// Colored diagnostics (honk0's are never colored)
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: Color,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse, resolve and check the files, which need not hold a program
    Check {
        /// Only lex and parse (a honk0 debugging aid)
        #[arg(long)]
        parse: bool,
        /// Print the program after this phase on standard output (a honk0
        /// debugging aid): parse, resolve, erase, lower_effects, typecheck,
        /// optimize, or bce
        #[arg(long, value_name = "phase", value_parser = clap::builder::PossibleValuesParser::new(honk0::runner::DUMP_PHASES))]
        dump_after: Option<String>,
        #[arg(required = true, value_name = "files")]
        files: Vec<PathBuf>,
    },
    /// Compile a program to a native executable, or to C99 when <out> ends in .c
    Build {
        /// The output (default: the file's name without .honk, here)
        #[arg(short = 'o', value_name = "out")]
        out: Option<PathBuf>,
        /// Build a static library for a C host (default: lib<name>.a)
        #[arg(long, alias = "library")]
        lib: bool,
        /// Build a library as --lib does and also write its header
        #[arg(long, value_name = "h")]
        header: Option<PathBuf>,
        /// Compile with the host C compiler (-O1) rather than the embedded tcc
        #[arg(long)]
        release: bool,
        file: PathBuf,
    },
    /// Build a program and run it with <args>
    Run {
        file: PathBuf,
        /// The program's arguments, after --
        #[arg(last = true, value_name = "args")]
        args: Vec<String>,
    },
    /// Run the repository's acceptance suite
    Test {
        /// Stop each case after parsing
        #[arg(long)]
        parse: bool,
        /// Stop each case after type checking
        #[arg(long)]
        typecheck: bool,
        /// Run programs through emitted C99 and the host C compiler
        #[arg(long)]
        native: bool,
        /// The repository's root
        #[arg(long, default_value = ".", value_name = "dir")]
        root: PathBuf,
    },
    #[command(hide = true)]
    JitWorker { manifest: PathBuf, start_idx: usize },
}

/// A program's status as the platform reports it: the low 8 bits of its
/// exit code, as a built binary's (tools §7.3).
fn status(code: i32) -> ExitCode {
    ExitCode::from(code as u8)
}

fn report(res: Result<(), String>) -> ExitCode {
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn test(root: &Path, dirs: &[PathBuf], parse: bool, typecheck: bool, native: bool) -> ExitCode {
    let (name, res) = if parse {
        ("honk0 test --parse", run_parse_suite(root, dirs))
    } else if typecheck {
        ("honk0 test --typecheck", run_typecheck_suite(root, dirs))
    } else {
        ("honk0 test", run_full_suite(root, dirs, native))
    };
    match res {
        Ok(st) => {
            let detail = if parse {
                format!("{} parse-rejection tests matched", st.rejected)
            } else if typecheck {
                format!("{} rejection tests matched", st.rejected)
            } else {
                format!(
                    "{} rejection tests matched, {} programs executed, {} tool cases run",
                    st.rejected, st.executed, st.tools
                )
            };
            println!(
                "{name}: {} files verified ({detail}, {})",
                st.total,
                st.tail()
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
            // Failures on standard error, then the summary line on standard
            // output (tools §7.1).
            println!("{name}: {} failure(s)", failures.len());
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> ExitCode {
    // Diagnostics are never colored, so every --color value prints the same.
    let _ = cli.color;
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let dirs = stdlib_dirs(cli.stdlib.as_deref(), exe_dir.as_deref());
    honk0::global_eval::set_init_stack(cli.init_stack);
    match cli.command {
        Commands::JitWorker {
            manifest,
            start_idx,
        } => status(honk0::jit::run_jit_worker(&manifest, start_idx)),
        Commands::Check {
            parse,
            dump_after,
            files,
        } => {
            if let Some(p) = dump_after {
                let _ = honk0::runner::DUMP_AFTER.set(p);
            }
            ExitCode::from(honk0::cli::check_files(&files, &dirs, parse))
        }
        Commands::Build {
            out,
            lib,
            header,
            release,
            file,
        } => {
            let lib = lib || header.is_some();
            if out.is_none() && honk0::cli_build::default_is_input(&file, lib) {
                use clap::CommandFactory;
                Cli::command()
                    .error(
                        clap::error::ErrorKind::ValueValidation,
                        format!(
                            "the default output of {} is the file itself; name one with -o",
                            file.display()
                        ),
                    )
                    .exit();
            }
            let opts = BuildOptions {
                out: out.as_deref(),
                lib,
                header: header.as_deref(),
                release,
            };
            report(build_file(&file, &opts, &dirs))
        }
        Commands::Run { file, args } => match run_file(&file, &args, &dirs) {
            Ok(code) => status(code),
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        },
        Commands::Test {
            parse,
            typecheck,
            native,
            root,
        } => {
            // The suite's own standard library is the repository's
            // `stdlib/` (testing.md), unless one is named.
            let named = cli.stdlib.as_deref().is_some_and(|s| !s.is_empty())
                || std::env::var("HONK_STDLIB").is_ok_and(|s| !s.is_empty());
            let dirs = if named {
                dirs
            } else {
                stdlib_dirs(Some(&root.join("stdlib").to_string_lossy()), None)
            };
            test(&root, &dirs, parse, typecheck, native)
        }
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "panic".to_string()
    }
}

fn main() -> ExitCode {
    // `--version` (or `-V`) after any command prints `honk0 <version>`
    // (tools §7.1, §7.6); words after `--` are a program's.
    if std::env::args()
        .skip(1)
        .take_while(|a| a != "--")
        .any(|a| a == "--version" || a == "-V")
    {
        println!("honk0 {}", honk0::VERSION);
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse();
    let _ = cli.admit; // accepted as written; honk0 always admits (stages §6.2)
    let _ = cli.trust; // accepted as written; honk0's builds are unverified (tools §7.6)
    // A panic is an internal compiler error: `internal error: <message>` and
    // status 3 (tools §7.3), never a bare panic trace. The hook only
    // records where it happened; the test runner catches its own cases'.
    std::panic::set_hook(Box::new(|info| {
        if let Some(l) = info.location()
            && let Ok(mut at) = PANIC_AT.lock()
        {
            *at = format!("{}:{}", l.file(), l.line());
        }
    }));
    // The passes run on the compiler's stack (cli_build.rs), and so do the
    // suite's checks on the pool's threads. Programs keep the stack of the
    // thread that runs them: a JIT worker's and `run`'s are the main thread.
    let _ = rayon::ThreadPoolBuilder::new()
        .stack_size(COMPILER_STACK)
        .build_global();
    let own_stack = matches!(
        cli.command,
        Commands::JitWorker { .. } | Commands::Run { .. }
    );
    let go = move || {
        if own_stack {
            run(cli)
        } else {
            on_compiler_stack(|| run(cli))
        }
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(go)) {
        Ok(code) => code,
        Err(payload) => {
            eprintln!("internal error: {}", panic_message(payload.as_ref()));
            if let Ok(at) = PANIC_AT.lock()
                && !at.is_empty()
            {
                eprintln!("  at {at}");
            }
            ExitCode::from(3)
        }
    }
}

/// Where the last panic happened, for the line after the internal error.
static PANIC_AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
