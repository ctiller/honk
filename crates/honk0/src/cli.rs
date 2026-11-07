//! The command line's reports (tools §7.2, §7.3): diagnostics in their line
//! form, the paths they name, and `check`.

use std::path::{Component, Path, PathBuf};

use crate::ast::Ast;
use crate::diag::Diagnostic;

/// `<path>: error: <message>`, for an input that cannot be read (tools
/// §7.2). The reason is the error's kind, the same on every host (§7.1).
pub fn read_error(path: &Path, e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    let why = match e.kind() {
        K::NotFound => "no such file".to_string(),
        K::PermissionDenied => "permission denied".to_string(),
        K::IsADirectory => "it is a directory".to_string(),
        K::InvalidData => "it is not UTF-8".to_string(),
        k => k.to_string(),
    };
    format!("{}: error: cannot read the file: {why}", path.display())
}

/// `<path>: error: cannot write the file: <reason>`, for an output.
pub fn write_error(path: &Path, e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    let why = match e.kind() {
        K::NotFound => "no such directory".to_string(),
        K::PermissionDenied => "permission denied".to_string(),
        K::IsADirectory => "it is a directory".to_string(),
        k => k.to_string(),
    };
    format!("{}: error: cannot write the file: {why}", path.display())
}

/// `error: <message>`, for an error with neither position nor file, its
/// detail (a C compiler's output) on the indented lines after it.
pub fn plain_error(message: &str, detail: &str) -> String {
    let mut s = format!("error: {message}");
    for l in detail.lines().filter(|l| !l.trim().is_empty()) {
        s.push_str("\n  ");
        s.push_str(l);
    }
    s
}

/// The `/`-separated, lexically normal form of `p`.
pub fn normal(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// `p`, a path some import resolved to, relative to the working directory
/// (tools §7.2): with `..` steps when it lies outside it.
pub fn relative_to_cwd(p: &str) -> String {
    let path = Path::new(p);
    let Ok(cwd) = std::env::current_dir() else {
        return p.to_string();
    };
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let abs = abs.canonicalize().unwrap_or_else(|_| normal(&abs));
    let cwd = cwd.canonicalize().unwrap_or(cwd);
    let a: Vec<Component> = abs.components().collect();
    let c: Vec<Component> = cwd.components().collect();
    let common = a.iter().zip(&c).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return p.to_string();
    }
    let mut parts: Vec<String> = vec!["..".to_string(); c.len() - common];
    parts.extend(
        a[common..]
            .iter()
            .map(|x| x.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// The files named on this process's command line, as loaded.
static NAMED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Records the files named on the command line, which diagnostics name as
/// written there.
pub fn set_named(files: &[PathBuf]) {
    let _ = NAMED.set(files.iter().map(|f| crate::loader::norm_path(f)).collect());
}

/// The path a diagnostic names: a file as named on the command line, an
/// imported module by the path it resolved to, relative to the working
/// directory (tools §7.2).
pub fn display_path(ast: &Ast, file_idx: usize) -> Option<String> {
    let (name, _) = ast.sources.get(file_idx)?;
    let named = NAMED.get().is_some_and(|n| n.contains(name));
    if file_idx == 0 || named || name.starts_with('<') {
        return Some(name.clone());
    }
    Some(relative_to_cwd(name))
}

/// A message's later lines, indented so they read as notes (tools §7.2).
fn indent_notes(message: &str) -> String {
    let mut lines = message.lines();
    let mut s = lines.next().unwrap_or("").to_string();
    for l in lines {
        s.push('\n');
        if !l.starts_with(char::is_whitespace) {
            s.push_str("  ");
        }
        s.push_str(l);
    }
    s
}

/// One diagnostic in tools §7.2's line form.
pub fn diag_line(ast: &Ast, d: &Diagnostic) -> String {
    let level = if d.warning { "warning" } else { "error" };
    let message = indent_notes(&d.message);
    match display_path(ast, d.file_idx) {
        Some(p) if d.line > 0 && d.col > 0 => {
            format!("{p}:{}:{}: {level}: {message}", d.line, d.col)
        }
        Some(p) => format!("{p}: {level}: {message}"),
        None => format!("{level}: {message}"),
    }
}

/// The report of a rejected input: its first error, the one acceptance
/// cases fix (tools §7.2). honk0 stops at it, so no later report is only a
/// consequence of it.
pub fn first_error(ast: &Ast) -> Option<String> {
    ast.diagnostics.first().map(|d| diag_line(ast, d))
}

/// The warnings on the input's own files, the standard library's left out.
pub fn warning_lines(ast: &Ast) -> Vec<String> {
    ast.warnings
        .iter()
        .filter(|w| !ast.stdlib_file(w.file_idx))
        .map(|w| diag_line(ast, w))
        .collect()
}

/// `check <files>`: the files as one program (tools §7.1), its warnings
/// and first error on standard error; status 1 when it is rejected or a
/// file cannot be read.
pub fn check_files(files: &[PathBuf], stdlib_dirs: &[PathBuf], parse_only: bool) -> u8 {
    set_named(files);
    let mut unreadable = false;
    for f in files {
        if let Err(e) = std::fs::read_to_string(f) {
            eprintln!("{}", read_error(f, &e));
            unreadable = true;
        }
    }
    if unreadable {
        return 1;
    }
    let res = if parse_only {
        crate::runner::check_files_parse(files, stdlib_dirs)
    } else {
        crate::runner::check_files(files, stdlib_dirs, true, false, true)
    };
    match res {
        Ok((_, ast)) => {
            for w in warning_lines(&ast) {
                eprintln!("{w}");
            }
            match first_error(&ast) {
                Some(e) => {
                    eprintln!("{e}");
                    1
                }
                None => 0,
            }
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
