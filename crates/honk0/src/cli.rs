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

/// Every error found in the files, in source order, one report line each
/// (tools §7.2): those of the check that made `first`, then those found
/// once the functions holding them are treated as broken, so that their
/// callers are not checked past a call of one and no later error is only a
/// consequence of an earlier one. None when `first` has no error.
pub fn error_report(
    files: &[PathBuf],
    stdlib_dirs: &[PathBuf],
    first: Ast,
    (library, nomain): (bool, bool),
) -> Option<String> {
    const MAX_ERRORS: usize = 20;
    let mut found: Vec<((usize, usize, usize), String)> = Vec::new();
    let mut held: Vec<crate::ast::FnId> = Vec::new();
    let add = |ast: &Ast, found: &mut Vec<_>, held: &mut Vec<_>| {
        let mut new = false;
        for d in &ast.diagnostics {
            let line = diag_line(ast, d);
            if !found.iter().any(|(_, l)| *l == line) {
                found.push(((d.file_idx, d.line, d.col), line));
                new = true;
            }
            if let Some(f) = crate::runner::function_at(ast, d)
                && !held.contains(&f)
            {
                held.push(f);
            }
        }
        new
    };
    add(&first, &mut found, &mut held);
    // Recovery needs only the owned reports and function IDs. Release the
    // failed check's arenas before allocating those of the next check.
    drop(first);
    let mut skipped = 0;
    while found.len() < MAX_ERRORS && held.len() > skipped {
        skipped = held.len();
        *crate::runner::SKIP_FNS.lock().unwrap() = held.clone();
        let Ok((_, ast)) = crate::runner::check_files(files, stdlib_dirs, library, nomain) else {
            break;
        };
        if !add(&ast, &mut found, &mut held) {
            break;
        }
    }
    crate::runner::SKIP_FNS.lock().unwrap().clear();
    found.sort();
    found.truncate(MAX_ERRORS);
    let lines: Vec<String> = found.into_iter().map(|e| e.1).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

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

/// A warning for each written `sorry` in the root package's files (tools
/// §7.2, §7.5), at the `sorry` with its reason, in source order. Erasure
/// leaves `by` blocks in the node arena, and a copy shares its original's
/// position.
pub fn sorry_warnings(ast: &Ast) -> Vec<String> {
    use crate::ast::NodeKind;
    let root = ast.file_pkg.first().copied();
    let mut found = std::collections::BTreeMap::new();
    for n in &ast.nodes {
        let NodeKind::Call { callee, args, .. } = &n.kind else {
            continue;
        };
        if !matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, ns } if name == "sorry" && ns.is_empty())
        {
            continue;
        }
        let f = n.line.file_idx;
        if ast.prelude_file == Some(f) || ast.file_pkg.get(f).copied() != root || ast.stdlib_file(f)
        {
            continue;
        }
        let reason = match args.first().map(|&a| &ast.nodes[a].kind) {
            Some(NodeKind::StrLit { val, .. }) => String::from_utf8_lossy(val).into_owned(),
            _ => String::new(),
        };
        found.entry((f, n.line.line, n.line.col)).or_insert(reason);
    }
    found
        .into_iter()
        .map(|((file_idx, line, col), reason)| {
            let d = Diagnostic {
                file_idx,
                line,
                col,
                message: format!("sorry: {reason}"),
                warning: true,
                ..Default::default()
            };
            diag_line(ast, &d)
        })
        .collect()
}

/// The line ending a report with `n` sorry warnings (tools §7.2).
pub fn sorry_total(n: usize) -> Option<String> {
    (n > 0).then(|| format!("warning: {n} sorry"))
}

/// `check <files>`: the files as one program (tools §7.1), its warnings
/// and errors on standard error; status 1 when it is rejected or a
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
        crate::runner::check_files(files, stdlib_dirs, false, true)
    };
    match res {
        Ok((_, ast)) => {
            let sorries = if parse_only {
                Vec::new()
            } else {
                sorry_warnings(&ast)
            };
            for w in warning_lines(&ast).iter().chain(&sorries) {
                eprintln!("{w}");
            }
            let report = if parse_only {
                first_error(&ast)
            } else {
                error_report(files, stdlib_dirs, ast, (false, true))
            };
            let status = match report {
                Some(e) => {
                    eprintln!("{e}");
                    1
                }
                None => 0,
            };
            if let Some(total) = sorry_total(sorries.len()) {
                eprintln!("{total}");
            }
            status
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
