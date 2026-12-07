use honk0::{
    ast::Ast,
    diag::Diagnostic,
    dump::dump_ast,
    loader::{SourceReplay, parse_program},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "honk-source-replay-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn parse(&self, path: &Path, text: &str) -> Ast {
        let mut ast = Ast::new();
        assert!(
            parse_program(path, text, &mut ast, std::slice::from_ref(&self.0)),
            "{:?}",
            ast.diagnostics
        );
        ast
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn dumped(ast: &Ast) -> String {
    let mut text = String::new();
    dump_ast(ast, &mut text);
    text
}

// Preserve identities as well as printable syntax: later cycle replay addresses
// functions by index and restores call-cycle knowledge onto those same IDs.
fn assert_same_program(expected: &Ast, actual: &Ast) {
    assert!(actual.diagnostics.is_empty(), "{:?}", actual.diagnostics);
    assert_eq!(dumped(expected), dumped(actual));
    assert_eq!(expected.sources, actual.sources);
    assert_eq!(expected.file_pkg, actual.file_pkg);
    assert_eq!(expected.prelude_file, actual.prelude_file);
    assert_eq!(expected.globals, actual.globals);
    assert_eq!(expected.topdecls, actual.topdecls);
    assert_eq!(
        format!("{:?}", expected.packages),
        format!("{:?}", actual.packages)
    );
    assert_eq!(
        format!("{:?}", expected.warnings),
        format!("{:?}", actual.warnings)
    );
    assert_eq!(expected.nodes.len(), actual.nodes.len());
    for (id, (a, b)) in expected.nodes.iter().zip(&actual.nodes).enumerate() {
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "node {id}");
    }
    assert_eq!(expected.types.len(), actual.types.len());
    for (id, (a, b)) in expected.types.iter().zip(&actual.types).enumerate() {
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "type {id}");
    }
    assert_eq!(expected.functions.len(), actual.functions.len());
    for (id, (a, b)) in expected.functions.iter().zip(&actual.functions).enumerate() {
        assert_eq!(
            (
                &a.ns,
                &a.name,
                a.line,
                a.body,
                a.outer,
                a.broken,
                a.broken_sig
            ),
            (
                &b.ns,
                &b.name,
                b.line,
                b.body,
                b.outer,
                b.broken,
                b.broken_sig
            ),
            "function {id}"
        );
    }
    assert_eq!(expected.namespaces.len(), actual.namespaces.len());
    for (name, a) in &expected.namespaces {
        let b = actual.namespaces.get(name).expect("namespace disappeared");
        assert_eq!(a.struct_map, b.struct_map, "{name}");
        assert_eq!(a.enum_map, b.enum_map, "{name}");
        assert_eq!(a.alias_map, b.alias_map, "{name}");
        assert_eq!(a.effect_map, b.effect_map, "{name}");
        assert_eq!(a.handler_map, b.handler_map, "{name}");
        assert_eq!(a.function_map, b.function_map, "{name}");
        assert_eq!(a.global_map, b.global_map, "{name}");
        assert_eq!(a.decl_kinds, b.decl_kinds, "{name}");
    }
}

#[test]
fn imports_replay_original_bytes_and_dependency_order_after_files_change() {
    let fixture = Fixture::new();
    let leaf = fixture.write(
        "leaf.honk",
        "let leaf_value: i64 = 7; fn leaf() -> i64 { leaf_value }\n",
    );
    let middle = fixture.write(
        "middle.honk",
        "import .leaf; let middle_value: i64 = leaf(); fn middle() -> i64 { middle_value }\n",
    );
    let source =
        "import .middle; let root_value: i64 = middle(); fn result() -> i64 { root_value }\n";
    let root = fixture.write("root.honk", source);
    let expected = fixture.parse(&root, source);
    let global_files: Vec<_> = expected
        .globals
        .iter()
        .map(|&n| expected.nodes[n].line.file_idx)
        .collect();
    let file = |name: &str| {
        expected
            .sources
            .iter()
            .position(|(p, _)| p.ends_with(name))
            .unwrap()
    };
    assert_eq!(
        global_files,
        vec![file("leaf.honk"), file("middle.honk"), file("root.honk")]
    );
    // Dependency initialization order must differ from root-first parse order.
    assert!(file("root.honk") < file("leaf.honk"));
    let replay = SourceReplay::capture(&expected);
    fs::write(&middle, "this is no longer a valid Honk module").unwrap();
    fs::remove_file(&leaf).unwrap();
    fs::remove_file(&root).unwrap();
    let mut actual = Ast::new();
    replay.restore(&mut actual);
    assert_same_program(&expected, &actual);
    // Restore onto an already populated arena too: no accumulated declarations.
    replay.restore(&mut actual);
    assert_same_program(&expected, &actual);
}

#[test]
fn nested_generic_types_and_skipped_functions_keep_identity_and_warnings() {
    let fixture = Fixture::new();
    let source = r#"
struct Box<T> { value: T }
fn outer<T>(value: T) -> T {
    type Local = T;
    struct Inner<U> { value: U }
    fn nested(x: Local) -> Local { x }
    return nested(value);
}
fn other() -> i64 { 1 }
"#;
    let root = fixture.write("nested.honk", source);
    let mut expected = fixture.parse(&root, source);
    let outer = expected
        .functions
        .iter()
        .position(|f| f.name == "outer")
        .unwrap();
    let nested = expected
        .functions
        .iter()
        .position(|f| f.name == "nested")
        .unwrap();
    assert!(expected.functions[nested].is_nested);
    assert!(!expected.functions[outer].generics.is_empty());
    expected.functions[outer].broken = true;
    expected.functions[nested].broken_sig = true;
    // A caller may retain a diagnostic produced before replay capture; do not
    // silently lose its source location or replace it with reparsing warnings.
    expected
        .warnings
        .push(Diagnostic::new(0, 3, 1, "retained source warning"));
    let replay = SourceReplay::capture(&expected);
    fs::remove_file(root).unwrap();
    let mut actual = Ast::new();
    replay.restore(&mut actual);
    assert_same_program(&expected, &actual);
    assert!(actual.functions[outer].broken && !actual.functions[outer].broken_sig);
    assert!(!actual.functions[nested].broken && actual.functions[nested].broken_sig);
}

#[test]
fn generated_program_handles_and_prelude_replay_without_loading_again() {
    let fixture = Fixture::new();
    let prelude = fixture.write("prelude.honk", "enum PreludeValue { Ready }\n");
    let source = r#"
program worker(value: i64) -> i64 / {} { value }
fn ready() -> PreludeValue { PreludeValue.Ready }
program main() / {} { let handle: Program<worker> = worker.build(7); handle.run(); }
"#;
    let root = fixture.write("program.honk", source);
    let expected = fixture.parse(&root, source);
    assert!(expected.prelude_file.is_some());
    assert!(expected.surface.synthetic.is_some());
    assert!(expected.surface.synthetic_file.is_some());
    assert!(
        expected
            .functions
            .iter()
            .any(|f| f.name == "__program_worker_build")
    );
    let replay = SourceReplay::capture(&expected);
    fs::remove_file(prelude).unwrap();
    fs::remove_file(root).unwrap();
    let mut actual = Ast::new();
    replay.restore(&mut actual);
    assert_same_program(&expected, &actual);
    assert_eq!(expected.surface.synthetic, actual.surface.synthetic);
    assert_eq!(
        expected.surface.synthetic_file,
        actual.surface.synthetic_file
    );
    // The same restored parsed program must also generate the same lowered
    // handler/program bodies, not just print the same source-level facade.
    let mut first = expected.clone();
    honk0::erase_proofs::erase_proofs(&mut first);
    honk0::lower_effects::lower_effects(&mut first);
    honk0::erase_proofs::erase_proofs(&mut actual);
    honk0::lower_effects::lower_effects(&mut actual);
    assert_same_program(&first, &actual);
}
