//! Package sources (language §11.1): where an import naming a source finds
//! its package, a directory or a repository at a ref.

use std::path::Path;

use crate::loader::{clean_path, norm_path};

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

pub(crate) fn is_absolute_source(text: &str) -> bool {
    let bytes = text.as_bytes();
    (!bytes.is_empty() && (bytes[0] == b'/' || bytes[0] == b'\\'))
        || (bytes.len() > 1 && bytes[1] == b':')
}

pub(crate) fn is_path_source(text: &str) -> bool {
    text == "."
        || text == ".."
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with(".\\")
        || text.starts_with("..\\")
        || is_absolute_source(text)
}

pub(crate) fn package_dir(dir: &str) -> String {
    let abs = clean_path(Path::new(dir));
    let mut s = norm_path(&abs);
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s.push('/');
    s
}

pub(crate) fn parse_package_source(text: &str, from_dir: &str) -> Result<PackageSource, String> {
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

pub(crate) fn same_source(a: &PackageSource, b: &PackageSource) -> bool {
    if a.is_path != b.is_path {
        false
    } else if a.is_path {
        a.dir == b.dir
    } else {
        a.url == b.url
    }
}

pub(crate) fn source_for_root(source: &PackageSource, root_dir: &str) -> String {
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

pub(crate) fn is_commit_hash(s: &str) -> bool {
    s.len() >= 7 && s.len() <= 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn git_cache_key(s: &PackageSource) -> String {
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

pub(crate) fn package_root(source: &PackageSource, name: &str) -> Result<String, String> {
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
