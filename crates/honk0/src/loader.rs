use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Package};
use crate::diag::{Diagnostic, Line};
use crate::frontmatter::split_frontmatter;
use crate::lexer::Lexer;
use crate::parser::Parser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageSource {
    pub text: String,
    pub is_path: bool,
    pub dir: String,
    pub url: String,
    pub ref_name: String,
}

#[derive(Debug, Clone)]
pub struct DeclaredPackage {
    pub source: PackageSource,
    pub pkg: usize,
    pub line: usize,
}

fn clean_path(p: &Path) -> PathBuf {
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

fn norm_path(p: &Path) -> String {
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

fn is_absolute_source(text: &str) -> bool {
    let bytes = text.as_bytes();
    (!bytes.is_empty() && (bytes[0] == b'/' || bytes[0] == b'\\'))
        || (bytes.len() > 1 && bytes[1] == b':')
}

fn is_path_source(text: &str) -> bool {
    text == "."
        || text == ".."
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with(".\\")
        || text.starts_with("..\\")
        || is_absolute_source(text)
}

fn package_dir(dir: &str) -> String {
    let abs = clean_path(Path::new(dir));
    let mut s = norm_path(&abs);
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s.push('/');
    s
}

fn parse_package_source(text: &str, from_dir: &str) -> Result<PackageSource, String> {
    if text.is_empty() {
        return Err("a package source is a path or a git repository".to_string());
    }
    if is_path_source(text) {
        let combined = if is_absolute_source(text) {
            text.to_string()
        } else {
            format!("{}{}", from_dir, text)
        };
        let dir = package_dir(&combined);
        return Ok(PackageSource {
            text: text.to_string(),
            is_path: true,
            dir,
            url: String::new(),
            ref_name: String::new(),
        });
    }
    let Some(at) = text.rfind('@') else {
        return Err(format!(
            "the git source {} needs a ref: host/owner/repo@tag, @branch or @commit",
            text
        ));
    };
    if at == 0 || text[at..].contains(':') {
        return Err(format!(
            "the git source {} needs a ref: host/owner/repo@tag, @branch or @commit",
            text
        ));
    }
    let ref_name = text[at + 1..].to_string();
    let repo = &text[..at];
    let url = if repo.contains("://") || repo.contains('@') {
        repo.to_string()
    } else {
        let slashes = repo.chars().filter(|&c| c == '/').count();
        if slashes == 1 {
            format!("https://github.com/{}", repo)
        } else if slashes >= 2 {
            format!("https://{}", repo)
        } else {
            return Err(format!(
                "the git source {} is not owner/repo@ref, host/owner/repo@ref or a URL",
                text
            ));
        }
    };
    if ref_name.is_empty() || url.is_empty() {
        return Err(format!(
            "the git source {} needs a repository and a ref",
            text
        ));
    }
    Ok(PackageSource {
        text: text.to_string(),
        is_path: false,
        dir: String::new(),
        url,
        ref_name,
    })
}

fn same_source(a: &PackageSource, b: &PackageSource) -> bool {
    if a.is_path != b.is_path {
        false
    } else if a.is_path {
        a.dir == b.dir
    } else {
        a.url == b.url
    }
}

fn source_for_root(source: &PackageSource, root_dir: &str) -> String {
    if !source.is_path {
        return source.text.clone();
    }
    let root_p = clean_path(Path::new(root_dir));
    let src_p = clean_path(Path::new(&source.dir));
    if let Ok(rel) = src_p.strip_prefix(&root_p) {
        let rel_str = norm_path(rel);
        let rel_trim = rel_str.trim_end_matches('/');
        if !rel_trim.starts_with("./") && !rel_trim.starts_with("../") {
            return format!("./{}", rel_trim);
        }
        return rel_trim.to_string();
    }
    source.text.clone()
}

fn is_commit_hash(s: &str) -> bool {
    s.len() >= 7 && s.len() <= 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn git_cache_key(s: &PackageSource) -> String {
    let mut key = s.url.clone();
    if let Some(pos) = key.find("://") {
        key = key[pos + 3..].to_string();
    }
    while key.ends_with('/') {
        key.pop();
    }
    if key.ends_with(".git") {
        key.truncate(key.len() - 4);
    }
    let is_safe = key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' || c == '/');
    let slash_count = key.chars().filter(|&c| c == '/').count();
    if !is_safe || slash_count != 2 || key.starts_with('/') {
        let repo = match key.rfind('/') {
            Some(pos) => &key[pos + 1..],
            None => key.as_str(),
        };
        let mut clean_repo: String = repo
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if clean_repo.is_empty() {
            clean_repo = "repo".to_string();
        }
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        s.url.hash(&mut hasher);
        let h = hasher.finish();
        key = format!("{}-{:08x}", clean_repo, (h as u32));
    }
    let ref_clean = if is_commit_hash(&s.ref_name) && s.ref_name.len() > 12 {
        &s.ref_name[..12]
    } else {
        &s.ref_name
    };
    let ref_clean: String = ref_clean
        .chars()
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect();
    format!("{}/{}", key, ref_clean)
}

fn package_root(source: &PackageSource, name: &str) -> Result<String, String> {
    let dir = if source.is_path {
        let p = Path::new(&source.dir);
        if !p.is_dir() {
            return Err(format!(
                "the package {}'s source {} is not a directory ({})",
                name, source.text, source.dir
            ));
        }
        source.dir.clone()
    } else {
        return Err(format!(
            "git packages are not supported in offline bootstrap: {}",
            source.text
        ));
    };
    let entry_file = Path::new(&dir).join(format!("{}.honk", name));
    if !entry_file.is_file() {
        return Err(format!(
            "the package {} at {} has no {}.honk",
            name, dir, name
        ));
    }
    Ok(dir)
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

pub fn parse_program(
    root_path: &Path,
    root_src: &str,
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
    queue.push((norm_root.clone(), 0));
    let mut fileof: HashMap<String, usize> = HashMap::new();
    let mut importsof: Vec<Vec<String>> = Vec::new();
    let mut importedat: HashMap<String, (usize, Line, Line)> = HashMap::new();
    let mut failedpkgs: HashSet<String> = HashSet::new();

    while let Some((path_str, pkg)) = queue.pop() {
        let contents = if ast.sources.is_empty() && path_str == norm_root {
            root_src.to_string()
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
        ast.sources.push((path_str.clone(), contents.clone()));
        ast.file_pkg.push(pkg);
        fileof.insert(path_str.clone(), file_idx);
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

    if ast.diagnostics.is_empty() {
        crate::resolve::resolve_type_names(ast);
    }

    ast.diagnostics.is_empty()
}
