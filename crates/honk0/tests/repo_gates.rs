use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let entries = fs::read_dir(dir).expect("read_dir");
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            walk_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn acceptance_paths_avoid_windows_reserved_characters() {
    let root = repo_root();
    let mut files = Vec::new();
    walk_files(&root.join("tests"), &mut files);
    let invalid: Vec<_> = files
        .iter()
        .filter(|file| {
            file.strip_prefix(&root).unwrap().components().any(|part| {
                let name = part.as_os_str().to_string_lossy();
                name.chars()
                    .any(|c| c.is_control() || "<>:\"\\|?*".contains(c))
                    || name.ends_with([' ', '.'])
            })
        })
        .map(|file| file.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    assert!(
        invalid.is_empty(),
        "Windows-invalid test paths: {invalid:?}"
    );
}

#[test]
fn enforce_doc_size_caps() {
    let root = repo_root();
    let docs_dir = root.join("docs");
    let mut files = Vec::new();
    walk_files(&docs_dir, &mut files);

    for file in files {
        let bytes = fs::metadata(&file).expect("metadata").len();
        let rel = file.strip_prefix(&root).unwrap_or(&file);
        let is_design = rel.starts_with(Path::new("docs").join("design"));
        let is_finding = rel.starts_with(Path::new("docs").join("findings"));
        let limit = if is_finding {
            2 * 1024
        } else if is_design {
            7 * 1024
        } else {
            10 * 1024
        };
        assert!(
            bytes <= limit,
            "{} is {} bytes, exceeding cap of {} bytes",
            rel.display(),
            bytes,
            limit
        );
    }
}

#[test]
fn enforce_findings_format_and_links() {
    let root = repo_root();
    let findings_dir = root.join("docs").join("findings");
    let mut files = Vec::new();
    walk_files(&findings_dir, &mut files);

    for file in files {
        let rel = file.strip_prefix(&root).unwrap_or(&file);
        assert_eq!(
            file.extension().and_then(|e| e.to_str()),
            Some("md"),
            "{} in docs/findings/ must have .md extension",
            rel.display()
        );
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        assert!(
            !stem.is_empty()
                && stem
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.'),
            "{} stem `{stem}` must be a lowercase slug",
            rel.display()
        );
        let content = fs::read_to_string(&file).expect("read finding");
        assert!(
            content.starts_with("# "),
            "{} must start with a `# ` heading",
            rel.display()
        );
        let mut cited_contract_paths = 0usize;
        let parts: Vec<&str> = content.split('`').collect();
        for (i, span) in parts.iter().enumerate() {
            if i % 2 == 0 {
                continue;
            }
            let token = span.trim();
            if !(token.starts_with("docs/")
                || token.starts_with("tests/")
                || token.starts_with("honki/")
                || token.starts_with("stdlib/")
                || token.starts_with("honkc/")
                || token.starts_with("crates/"))
            {
                continue;
            }
            if token.contains('*') || token.ends_with('/') {
                continue;
            }
            assert!(
                !token.contains(' ') && !token.contains('<') && !token.contains('>'),
                "{} has malformed backticked path `{token}`",
                rel.display()
            );
            let path_part = token
                .split('#')
                .next()
                .unwrap_or(token)
                .split(':')
                .next()
                .unwrap_or(token);
            let target = root.join(path_part);
            assert!(
                target.is_file(),
                "{} cites non-existent file path `{path_part}`",
                rel.display()
            );
            if path_part.starts_with("docs/")
                || path_part.starts_with("tests/")
                || path_part.starts_with("honki/")
            {
                cited_contract_paths += 1;
            }
        }
        assert!(
            cited_contract_paths >= 1,
            "{} must cite at least one existing backticked file path in docs/, tests/, or honki/",
            rel.display()
        );
    }
}

fn numbered_shard(stem: &str) -> bool {
    stem.as_bytes()
        .windows(6)
        .any(|name| &name[..5] == b"_part" && name[5].is_ascii_digit())
}

#[test]
fn numbered_shards_require_a_number() {
    for name in ["code_part1", "code_part2", "code_part12", "code_part3_ops"] {
        assert!(numbered_shard(name), "{name}");
    }
    for name in ["emit_part", "partition", "code_partition", "code_parts"] {
        assert!(!numbered_shard(name), "{name}");
    }
}

#[test]
fn enforce_impl_loc_and_module_hygiene() {
    let root = repo_root();
    let impl_dirs = [
        "bench", "crates", "honkc", "honki", "honkfmt", "machine", "stdlib",
    ];
    let mut files = Vec::new();
    for d in impl_dirs {
        walk_files(&root.join(d), &mut files);
    }

    for file in files {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "rs" | "honk" | "c" | "h") {
            continue;
        }
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let rel = file.strip_prefix(&root).unwrap_or(&file);
        assert!(
            !numbered_shard(stem),
            "{} uses banned numbered shard filename",
            rel.display()
        );
        let content = fs::read_to_string(&file).expect("read source file");
        let lines = content.lines().count();
        assert!(
            lines <= 750,
            "{} has {} lines, exceeding cap of 750 LOC",
            rel.display(),
            lines
        );
        if matches!(ext, "c" | "h") {
            assert!(
                !content.contains(".inc\"") && !content.contains(".c\""),
                "{} uses banned C .inc/.c #include stitching",
                rel.display()
            );
        }
        if ext == "rs" && !rel.ends_with("repo_gates.rs") {
            for banned in [
                "#[path",
                "#![path",
                "include!(",
                "include_str!(",
                "include_bytes!(",
                "#[allow(",
                "#![allow(",
            ] {
                assert!(
                    !content.contains(banned),
                    "{} uses banned construct `{banned}`",
                    rel.display()
                );
            }
        }
    }
}

#[test]
fn enforce_rustfmt_clean() {
    let status = Command::new("cargo")
        .args(["fmt", "--all", "--", "--check"])
        .current_dir(repo_root())
        .status()
        .expect("run cargo fmt");
    assert!(status.success(), "cargo fmt --all -- --check failed");
}

#[test]
fn enforce_honkfmt_clean() {
    let root = repo_root();
    let out = Command::new(env!("CARGO_BIN_EXE_honk0"))
        .args(["run", "honkfmt/main.honk", "--", "--check"])
        .args([
            "bench", "honkc", "honki", "honkfmt", "machine", "stdlib", "ports",
        ])
        .current_dir(&root)
        .output()
        .expect("run honkfmt");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let errors: Vec<&str> = stderr
        .lines()
        .filter(|l| l.contains(": error: ") || l.contains("internal error"))
        .collect();
    assert!(
        errors.is_empty(),
        "honkfmt rejected files:\n{}",
        errors.join("\n")
    );
    let unformatted: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    let baseline =
        fs::read_to_string(root.join("honkfmt/baseline.txt")).expect("read honkfmt/baseline.txt");
    let listed: BTreeSet<String> = baseline
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    let new: Vec<&String> = unformatted.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "not in canonical form; format with `honk0 run honkfmt/main.honk -- <paths>`: {new:?}"
    );
    let stale: Vec<&String> = listed.difference(&unformatted).collect();
    assert!(
        stale.is_empty(),
        "in canonical form, so remove from honkfmt/baseline.txt: {stale:?}"
    );
}

#[test]
fn enforce_acceptance_test_frontmatter_links() {
    let root = repo_root();
    let tests_dir = root.join("tests");
    let mut files = Vec::new();
    walk_files(&tests_dir, &mut files);
    let mut doc_cache: HashMap<String, String> = HashMap::new();

    for file in files {
        if file.extension().and_then(|e| e.to_str()) != Some("honk") {
            continue;
        }
        let rel = file.strip_prefix(&root).unwrap_or(&file);
        let content = fs::read_to_string(&file).expect("read .honk test");
        // A source may open with a byte-order mark, which the language ignores (§2).
        let content = content.strip_prefix('\u{feff}').unwrap_or(&content);
        let rest = content
            .strip_prefix("---\n")
            .or_else(|| content.strip_prefix("---\r\n"))
            .unwrap_or_else(|| panic!("{} must open with `---` frontmatter", rel.display()));
        let (frontmatter, _) = rest
            .split_once("\n---")
            .unwrap_or_else(|| panic!("{} has unclosed `---` frontmatter", rel.display()));
        assert!(
            frontmatter.contains("spec:"),
            "{} frontmatter must contain a `spec:` link to docs/design/",
            rel.display()
        );
        let is_ok = frontmatter.contains("expect: \"ok\"");
        let is_reject = frontmatter.contains("expect: \"reject\"");
        let is_helper = frontmatter.contains("expect: \"helper\"");
        let is_tool = frontmatter.contains("expect: \"tool\"");
        assert!(
            is_ok || is_reject || is_helper || is_tool,
            "{} frontmatter must declare expect: \"ok\", \"reject\", \"helper\", or \"tool\"",
            rel.display()
        );
        if is_reject {
            for field in ["counterpart:", "phase:", "line:", "column:", "message:"] {
                assert!(
                    frontmatter.contains(field),
                    "{} (`expect: \"reject\"`) missing required field `{field}`",
                    rel.display()
                );
            }
            let all_lines: Vec<&str> = content.lines().collect();
            let fm_end_line = frontmatter.lines().count() + 2;
            let mut line_num: Option<usize> = None;
            let mut col_num: Option<usize> = None;
            let mut is_parse = false;
            for line in frontmatter.lines() {
                if let Some(v) = line.strip_prefix("line: ") {
                    line_num = v.trim().parse().ok();
                } else if let Some(v) = line.strip_prefix("column: ") {
                    col_num = v.trim().parse().ok();
                } else if let Some(v) = line.strip_prefix("phase: ") {
                    is_parse = v.trim() == "\"parse\"";
                    assert!(
                        matches!(v.trim(), "\"parse\"" | "\"typecheck\"" | "\"proof\""),
                        "{} has invalid phase `{v}`",
                        rel.display()
                    );
                }
            }
            let ln = line_num.unwrap_or(0);
            let col = col_num.unwrap_or(0);
            let eof_ok =
                is_parse && content.ends_with('\n') && ln == all_lines.len() + 1 && col == 1;
            assert!(
                ln > fm_end_line && (ln <= all_lines.len() || eof_ok),
                "{} line {ln} out of bounds (frontmatter ends at {fm_end_line}, total {})",
                rel.display(),
                all_lines.len()
            );
            if !eof_ok {
                let target = all_lines[ln - 1];
                assert!(
                    !target.trim().is_empty() && col >= 1 && col <= target.len() + 1,
                    "{} line {ln} column {col} invalid for target line of len {}",
                    rel.display(),
                    target.len()
                );
            }
        }
        let mut spec_count = 0;
        for line in frontmatter.lines() {
            if let Some(cp) = line.strip_prefix("counterpart: \"")
                && let Some(cp_path) = cp.strip_suffix('"')
            {
                let cp_text = doc_cache.entry(cp_path.to_string()).or_insert_with(|| {
                    let full_cp = root.join(cp_path);
                    assert!(
                        full_cp.exists(),
                        "{} cites non-existent counterpart `{cp_path}`",
                        rel.display()
                    );
                    fs::read_to_string(&full_cp).expect("read counterpart")
                });
                assert!(
                    cp_text.contains("expect: \"ok\""),
                    "{} counterpart `{cp_path}` must have `expect: \"ok\"`",
                    rel.display()
                );
            }
            for part in line.split('"') {
                if let Some((doc_path, section)) = part.split_once('#')
                    && doc_path.starts_with("docs/design/")
                {
                    let doc_text = doc_cache.entry(doc_path.to_string()).or_insert_with(|| {
                        let full_doc = root.join(doc_path);
                        assert!(
                            full_doc.exists(),
                            "{} cites non-existent spec file `{doc_path}`",
                            rel.display()
                        );
                        fs::read_to_string(&full_doc).expect("read spec file")
                    });
                    assert!(
                        doc_text
                            .lines()
                            .any(|l| l.starts_with('#') && l.contains(section)),
                        "{} cites missing heading `{section}` in `{doc_path}`",
                        rel.display()
                    );
                    spec_count += 1;
                }
            }
        }
        assert!(
            spec_count >= 1,
            "{} must resolve at least one docs/design/#section link",
            rel.display()
        );
    }
}

#[test]
fn enforce_baseline_sections() {
    let root = repo_root();
    let impls = ["honk0", "honkc", "honki"];
    let order = ["shared", "lag", "unsound", "incomplete"];
    let mut entries: HashMap<&str, HashMap<String, String>> = HashMap::new();

    for name in impls {
        let path = root.join("tests/baseline").join(format!("{name}.txt"));
        let text = fs::read_to_string(&path).expect("read baseline");
        let mut cur: Option<usize> = None;
        let mut map = HashMap::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(sec) = line.strip_prefix("## ") {
                let sec = sec.trim();
                let idx = order.iter().position(|s| *s == sec).unwrap_or_else(|| {
                    panic!("{}: unknown baseline section `## {sec}`", path.display())
                });
                if let Some(prev) = cur {
                    assert!(
                        idx > prev,
                        "{}: section `## {sec}` out of order",
                        path.display()
                    );
                }
                cur = Some(idx);
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let sec_idx = cur.unwrap_or_else(|| {
                panic!(
                    "{}: entry `{line}` precedes any `## ` section",
                    path.display()
                )
            });
            let case = line.strip_prefix("native: ").unwrap_or(line).trim();
            assert!(
                root.join(case).is_file(),
                "{}: missing case `{case}`",
                path.display()
            );
            assert!(
                map.insert(case.to_string(), order[sec_idx].to_string())
                    .is_none(),
                "{}: duplicate entry `{case}`",
                path.display()
            );
        }
        entries.insert(name, map);
    }

    for name in impls {
        for (case, sec) in &entries[name] {
            let content = fs::read_to_string(root.join(case)).expect("read case");
            let fm = honk0::frontmatter::split_frontmatter(&content)
                .unwrap_or_else(|e| panic!("{case}: {e}"));
            let is_reject = fm.expect.as_deref() == Some("reject");
            let is_tool = fm.expect.as_deref() == Some("tool");
            let honk0_runs_tool = fm
                .command
                .as_deref()
                .is_none_or(honk0::tool_cases::in_subset);
            let parse_only = content.contains("// parse-only:");
            let in_all = impls.iter().all(|o| entries[o].contains_key(case));
            let must_be_lag = !in_all
                && (!entries["honkc"].contains_key(case)
                    || (is_tool && honk0_runs_tool && !entries["honk0"].contains_key(case))
                    || (!is_tool
                        && is_reject
                        && match fm.phase.as_deref() {
                            Some("parse") => impls.iter().any(|o| !entries[o].contains_key(case)),
                            Some("typecheck") => {
                                !entries["honki"].contains_key(case)
                                    || (!parse_only && !entries["honk0"].contains_key(case))
                            }
                            _ => false,
                        }));

            if in_all {
                assert_eq!(
                    sec, "shared",
                    "tests/baseline/{name}.txt: `{case}` is in all baselines so belongs in `## shared`, found `## {sec}`"
                );
            } else {
                assert_ne!(
                    sec, "shared",
                    "tests/baseline/{name}.txt: `{case}` is missing from another baseline so cannot be in `## shared`"
                );
                if must_be_lag {
                    assert_eq!(
                        sec, "lag",
                        "tests/baseline/{name}.txt: `{case}` passes another implementation with all phases checked so belongs in `## lag`, found `## {sec}`"
                    );
                } else if sec == "unsound" {
                    assert!(
                        is_reject,
                        "tests/baseline/{name}.txt: non-rejection `{case}` cannot be in `## unsound`"
                    );
                }
            }
        }
    }
}
