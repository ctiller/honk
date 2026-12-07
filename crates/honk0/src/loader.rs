use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Package};
use crate::diag::{Diagnostic, Line};
use crate::frontmatter::split_frontmatter;
use crate::lexer::Lexer;
use crate::packages::*;
use crate::parser::Parser;

mod replay;
pub use replay::SourceReplay;

pub(crate) fn clean_path(p: &Path) -> PathBuf {
    if let Ok(canon) = p.canonicalize() {
        let s = canon.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            PathBuf::from(stripped)
        } else {
            canon
        }
    } else {
        p.to_path_buf()
    }
}

pub fn norm_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}
fn norm_str(s: &str) -> String {
    s.replace('\\', "/")
}

fn dir_of(path: &str) -> String {
    let p = norm_str(path);
    match p.rfind('/') {
        Some(pos) => p[..=pos].to_string(),
        None => String::new(),
    }
}

fn norm_dir(dir: &Path) -> String {
    let mut s = norm_path(dir);
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s.push('/');
    s
}

fn collect_honk_files_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().is_some_and(|ext| ext == "honk") {
                files.push(p);
            }
        }
    }
    files.sort();
    files
}

fn get_or_create_stdlib_pkg(ast: &mut Ast, dir: &str) -> usize {
    for (i, p) in ast.packages.iter().enumerate() {
        if p.stdlib && p.root == dir {
            return i;
        }
    }
    let idx = ast.packages.len();
    ast.packages.push(Package {
        name: "stdlib".to_string(),
        root: dir.to_string(),
        stdlib: true,
        cache_key: String::new(),
        builtin: -1,
        ..Default::default()
    });
    idx
}

pub fn stdlib_dirs(flag_dir: Option<&str>, bin_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(flag) = flag_dir
        && !flag.is_empty()
    {
        cands.push(PathBuf::from(flag));
    }
    if let Ok(env) = std::env::var("HONK_STDLIB")
        && !env.is_empty()
    {
        cands.push(PathBuf::from(env));
    }
    if let Ok(env) = std::env::var("GOOSE_STDLIB")
        && !env.is_empty()
    {
        cands.push(PathBuf::from(env));
    }
    if let Some(bin) = bin_dir {
        cands.push(bin.join("stdlib"));
        cands.push(bin.join("../stdlib"));
        cands.push(bin.join("../../stdlib"));
        cands.push(bin.join("../../../stdlib"));
    }
    cands.push(PathBuf::from("stdlib"));

    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for cand in cands {
        let clean = clean_path(&cand);
        if seen.insert(clean.clone()) {
            dirs.push(clean);
        }
    }
    dirs
}

/// The next file to read: the queue's, then the prelude if one is needed.
fn next_file(
    queue: &mut Vec<(String, usize)>,
    ast: &mut Ast,
    prelude: &str,
    prelude_dir: &mut Option<String>,
) -> Option<(String, usize, bool)> {
    if let Some((path, pkg)) = queue.pop() {
        return Some((path, pkg, false));
    }
    if prelude_dir.is_some() {
        let dir = prelude_dir.take().unwrap();
        let pkg = get_or_create_stdlib_pkg(ast, &dir);
        return Some((prelude.to_string(), pkg, false));
    }
    if ast.surface.synthetic.is_none()
        && let Some(text) = crate::ast::programs::handle_source(ast)
    {
        ast.surface.synthetic = Some(text);
        return Some((crate::ast::programs::SOURCE.to_string(), 0, true));
    }
    None
}

pub fn parse_program(
    root_path: &Path,
    root_src: &str,
    ast: &mut Ast,
    stdlib_dirs: &[PathBuf],
) -> bool {
    parse_program_files(root_path, root_src, &[], ast, stdlib_dirs)
}

/// Loads the program whose package root is `root_path` and whose other
/// modules include `extras`: the files of one command line (tools §7.1),
/// read in that order right after the root, before any import.
pub fn parse_program_files(
    root_path: &Path,
    root_src: &str,
    extras: &[PathBuf],
    ast: &mut Ast,
    stdlib_dirs: &[PathBuf],
) -> bool {
    let norm_root = norm_path(root_path);
    let root_dir = dir_of(&norm_root);
    let stem = root_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();

    ast.packages.push(Package {
        name: stem,
        root: root_dir.clone(),
        stdlib: false,
        cache_key: String::new(),
        builtin: -1,
        ..Default::default()
    });

    let mut declared: HashMap<String, DeclaredPackage> = HashMap::new();
    let mut queue: Vec<(String, usize)> = Vec::new();
    let mut loaded: HashSet<String> = HashSet::from([norm_root.clone()]);
    if let Some(parent) = root_path.parent()
        && let Some(grand) = parent.parent()
        && stdlib_dirs.iter().any(|sd| {
            let a = norm_path(sd);
            let b = norm_path(grand);
            a.strip_prefix("./").unwrap_or(&a) == b.strip_prefix("./").unwrap_or(&b)
        })
    {
        for p in collect_honk_files_sorted(parent).into_iter().rev() {
            let np = norm_path(&p);
            if loaded.insert(np.clone()) {
                queue.push((np, 0));
            }
        }
        if let Some(mod_name) = parent.file_name().and_then(|s| s.to_str()) {
            let entry = grand.join(format!("{mod_name}.honk"));
            if entry.is_file() {
                let np = norm_path(&entry);
                if loaded.insert(np.clone()) {
                    queue.push((np, 0));
                }
            }
        }
    }
    // The prelude (effects §3.5) is what every module sees without an import;
    // it is read once the program names one of its effects.
    let mut prelude = String::new();
    let mut prelude_dir = None;
    if let Some(dir) = stdlib_dirs
        .iter()
        .find(|d| d.join("prelude.honk").is_file())
    {
        let dir_norm = norm_dir(dir);
        prelude = format!("{dir_norm}prelude.honk");
        if clean_path(Path::new(&prelude)) == clean_path(root_path) {
            prelude = norm_root.clone();
        } else if loaded.insert(prelude.clone()) {
            prelude_dir = Some(dir_norm);
        }
    }
    queue.push((norm_root.clone(), 0));
    let mut fileof: HashMap<String, usize> = HashMap::new();
    let mut importsof: Vec<Vec<String>> = Vec::new();
    let mut importedat: HashMap<String, (usize, Line, Line)> = HashMap::new();
    let mut failedpkgs: HashSet<String> = HashSet::new();

    while let Some((path_str, pkg, generated)) =
        next_file(&mut queue, ast, &prelude, &mut prelude_dir)
    {
        let contents = if ast.sources.is_empty() && path_str == norm_root {
            root_src.to_string()
        } else if generated {
            ast.surface.synthetic.clone().unwrap_or_default()
        } else {
            match std::fs::read_to_string(&path_str) {
                Ok(c) => c,
                Err(_) => {
                    if let Some(&(importer_idx, imp_line, imp_end)) = importedat.get(&path_str) {
                        let mut d = Diagnostic::new(
                            importer_idx,
                            imp_line.line,
                            imp_line.col,
                            format!("cannot open file: {}", path_str),
                        );
                        if imp_end.line > 0 {
                            d.end_line = imp_end.line;
                            d.end_col = imp_end.col;
                        }
                        ast.report(d);
                    } else {
                        ast.report(Diagnostic::new(
                            0,
                            1,
                            1,
                            format!("cannot open file: {}", path_str),
                        ));
                    }
                    continue;
                }
            }
        };

        let (body_offset, body_line) = match split_frontmatter(&contents) {
            Ok(fm) => (fm.body_offset, fm.body_line),
            Err(e) => {
                let file_idx = ast.sources.len();
                ast.report(Diagnostic::new(
                    file_idx,
                    1,
                    1,
                    format!("frontmatter error: {}", e),
                ));
                (0, 1)
            }
        };

        let file_idx = ast.sources.len();
        if path_str == prelude {
            ast.prelude_file = Some(file_idx);
        }
        ast.sources.push((path_str.clone(), contents.clone()));
        if generated {
            ast.surface.synthetic_file = Some(file_idx);
        }
        ast.file_pkg.push(pkg);
        if !generated {
            fileof.insert(path_str.clone(), file_idx);
        }
        importsof.push(Vec::new());

        let lex = Lexer::new(&contents, file_idx, body_offset, body_line, ast);
        let mut parser = Parser::new(lex, ast, file_idx);
        parser.parse_top();

        for imp in parser.imports {
            let mut pkg_name = String::new();
            let resolve_result: Result<(usize, Vec<String>), String> = (|| {
                if !imp.source.is_empty() {
                    if failedpkgs.contains(&imp.path) {
                        return Ok((pkg, Vec::new()));
                    }
                    pkg_name = imp.path.clone();
                    let src = parse_package_source(&imp.source, &dir_of(&path_str))?;
                    let imp_pkg = if file_idx == 0 {
                        if declared.contains_key(&imp.path) {
                            return Err(format!("the package {} is declared twice", imp.path));
                        }
                        let root = package_root(&src, &imp.path)?;
                        let p_idx = ast.packages.len();
                        ast.packages.push(Package {
                            name: imp.path.clone(),
                            root: root.clone(),
                            stdlib: false,
                            cache_key: if !src.is_path {
                                git_cache_key(&src)
                            } else {
                                String::new()
                            },
                            builtin: -1,
                            ..Default::default()
                        });
                        declared.insert(
                            imp.path.clone(),
                            DeclaredPackage {
                                source: src,
                                pkg: p_idx,
                                line: imp.line.line,
                            },
                        );
                        p_idx
                    } else {
                        let dp = match declared.get(&imp.path) {
                            Some(dp) => dp,
                            None => {
                                return Err(format!(
                                    "{} needs the package {}: add\n    import {} from \"{}\";\nto {} (packages are declared by the root file only)",
                                    ast.packages[pkg].name,
                                    imp.path,
                                    imp.path,
                                    source_for_root(&src, &root_dir),
                                    norm_root
                                ));
                            }
                        };
                        if !same_source(&dp.source, &src) {
                            return Err(format!(
                                "{} needs the package {} from {}, which {}:{} declared from a different source, {}",
                                ast.packages[pkg].name,
                                imp.path,
                                src.text,
                                norm_root,
                                dp.line,
                                dp.source.text
                            ));
                        }
                        if dp.source.ref_name != src.ref_name {
                            let mut d = Diagnostic::new(
                                file_idx,
                                imp.line.line,
                                imp.line.col,
                                format!(
                                    "{} needs the package {} at {}, which {}:{} declares at {}",
                                    ast.packages[pkg].name,
                                    imp.path,
                                    src.ref_name,
                                    norm_root,
                                    dp.line,
                                    dp.source.ref_name
                                ),
                            );
                            if imp.end.line > 0 {
                                d.end_line = imp.end.line;
                                d.end_col = imp.end.col;
                            }
                            ast.warn(d);
                        }
                        dp.pkg
                    };
                    let target_path = format!("{}{}.honk", ast.packages[imp_pkg].root, imp.path);
                    Ok((imp_pkg, vec![target_path]))
                } else if imp.relative {
                    let target_path =
                        format!("{}{}.honk", dir_of(&path_str), imp.path.replace('.', "/"));
                    Ok((pkg, vec![target_path]))
                } else {
                    let path_norm = imp.path.replace('.', "/");
                    let local = format!("{}{}.honk", ast.packages[pkg].root, path_norm);
                    let (first, rest) = match path_norm.find('/') {
                        Some(pos) => (&path_norm[..pos], &path_norm[pos + 1..]),
                        None => (path_norm.as_str(), path_norm.as_str()),
                    };
                    let is_own_pkg = declared.get(first).is_some_and(|dp| dp.pkg == pkg);
                    let dec = if is_own_pkg {
                        None
                    } else {
                        declared.get(first)
                    };
                    if dec.is_none() && failedpkgs.contains(first) {
                        return Ok((pkg, Vec::new()));
                    }
                    if let Some(dp) = dec {
                        if Path::new(&local).is_file() {
                            let imp_name = imp.path.replace('/', ".");
                            return Err(format!(
                                "{} is both a file of this package ({}) and the declared package {}'s module",
                                imp_name, local, first
                            ));
                        }
                        let imp_pkg = dp.pkg;
                        let target_path = format!("{}{}.honk", ast.packages[imp_pkg].root, rest);
                        Ok((imp_pkg, vec![target_path]))
                    } else if Path::new(&local).is_file() {
                        Ok((pkg, vec![local]))
                    } else {
                        let mut found = None;
                        for dir in stdlib_dirs {
                            let dir_norm = norm_dir(dir);
                            let cand_file = format!("{}{}.honk", dir_norm, path_norm);
                            if Path::new(&cand_file).is_file() {
                                let stdlib_p = get_or_create_stdlib_pkg(ast, &dir_norm);
                                found = Some((stdlib_p, vec![cand_file]));
                                break;
                            }
                            let cand_dir = format!("{}{}", dir_norm, path_norm);
                            if Path::new(&cand_dir).is_dir() {
                                let files = collect_honk_files_sorted(Path::new(&cand_dir));
                                if !files.is_empty() {
                                    let stdlib_p = get_or_create_stdlib_pkg(ast, &dir_norm);
                                    let paths: Vec<String> =
                                        files.into_iter().map(|p| norm_path(&p)).collect();
                                    found = Some((stdlib_p, paths));
                                    break;
                                }
                            }
                        }
                        if let Some(res) = found {
                            Ok(res)
                        } else {
                            let name = imp.path.replace('/', ".");
                            let mut msg = format!(
                                "cannot find the module {}, looked for\n    {}",
                                name, local
                            );
                            let mut have_std = false;
                            for dir in stdlib_dirs {
                                let dir_norm = norm_dir(dir);
                                let std_file = format!("{}std.honk", dir_norm);
                                let std_dir = format!("{}std", dir_norm);
                                if Path::new(&std_file).is_file() || Path::new(&std_dir).is_dir() {
                                    have_std = true;
                                    let cand = format!("{}{}.honk", dir_norm, path_norm);
                                    msg.push_str(&format!("\n    {}", cand));
                                }
                            }
                            if !have_std {
                                msg.push_str("\nand found no standard library, looking in");
                                for dir in stdlib_dirs {
                                    msg.push_str(&format!("\n    {}", norm_dir(dir)));
                                }
                                msg.push_str("\nset --stdlib or HONK_STDLIB to its directory");
                            }
                            Err(msg)
                        }
                    }
                }
            })();

            match resolve_result {
                Ok((imp_pkg, targets)) => {
                    for target in targets {
                        importsof[file_idx].push(target.clone());
                        if loaded.insert(target.clone()) {
                            queue.push((target.clone(), imp_pkg));
                            importedat.insert(target, (file_idx, imp.line, imp.end));
                        }
                    }
                }
                Err(err_msg) => {
                    let (report_file_idx, report_line, report_col, end_line, end_col) =
                        if file_idx != 0 && err_msg.contains("needs the package") {
                            if err_msg.contains("declared from a different source") {
                                if let Some(dp) = declared.get(&imp.path) {
                                    (0, dp.line, 1, dp.line, 2)
                                } else {
                                    (
                                        file_idx,
                                        imp.line.line,
                                        imp.line.col,
                                        imp.end.line,
                                        imp.end.col,
                                    )
                                }
                            } else if let Some(&(importer_idx, imp_line, imp_end)) =
                                importedat.get(&path_str)
                            {
                                (
                                    importer_idx,
                                    imp_line.line,
                                    imp_line.col,
                                    imp_end.line,
                                    imp_end.col,
                                )
                            } else {
                                (
                                    file_idx,
                                    imp.line.line,
                                    imp.line.col,
                                    imp.end.line,
                                    imp.end.col,
                                )
                            }
                        } else {
                            (
                                file_idx,
                                imp.line.line,
                                imp.line.col,
                                imp.end.line,
                                imp.end.col,
                            )
                        };
                    let mut d = Diagnostic::new(report_file_idx, report_line, report_col, err_msg);
                    if end_line > 0 {
                        d.end_line = end_line;
                        d.end_col = end_col;
                    }
                    ast.report(d);
                    if !pkg_name.is_empty() && !declared.contains_key(&pkg_name) {
                        failedpkgs.insert(pkg_name);
                    }
                }
            }
        }
        if file_idx == 0 {
            for p in extras.iter().rev() {
                let np = norm_path(p);
                if loaded.insert(np.clone()) {
                    queue.push((np, 0));
                }
            }
        }
    }

    let num_sources = ast.sources.len();
    let mut rank = vec![0usize; num_sources];
    let mut state = vec![0u8; num_sources];
    let mut next = 0usize;

    fn visit(
        f: usize,
        state: &mut [u8],
        rank: &mut [usize],
        next: &mut usize,
        importsof: &[Vec<String>],
        fileof: &HashMap<String, usize>,
    ) {
        if state[f] != 0 {
            return;
        }
        state[f] = 1;
        if let Some(imps) = importsof.get(f) {
            for p in imps {
                if let Some(&target) = fileof.get(p) {
                    visit(target, state, rank, next, importsof, fileof);
                }
            }
        }
        state[f] = 2;
        rank[f] = *next;
        *next += 1;
    }

    for i in 0..num_sources {
        visit(i, &mut state, &mut rank, &mut next, &importsof, &fileof);
    }

    ast.globals.sort_by_key(|&node_id| {
        let f_idx = ast.nodes[node_id].line.file_idx;
        rank.get(f_idx).copied().unwrap_or(0)
    });

    finish_parse(ast)
}

fn finish_parse(ast: &mut Ast) -> bool {
    if ast.diagnostics.is_empty() {
        crate::ast::scopes::split_layers(ast);
        crate::ast::scopes::check_namespace_names(ast);
    }
    if ast.diagnostics.is_empty() {
        crate::resolve_local::bind(ast);
        crate::resolve::resolve_type_names(ast);
    }

    ast.diagnostics.is_empty()
}
