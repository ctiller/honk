use honk0::{ast::Ast, loader::parse_program};
use std::path::Path;

#[test]
fn guard_preserves_declaration_ownership() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    for declarations in [
        "type T = i64; type T = bool; guard true else { return; }",
        "struct T {} enum T { Item } guard true else { return; }",
        "guard true else { return; } type T = i64; type T = bool;",
    ] {
        let mut ast = Ast::new();
        let source = format!("fn probe() {{ {declarations} }}");
        assert!(!parse_program(
            Path::new("guard-types.honk"),
            &source,
            &mut ast,
            &[repo.join("stdlib")]
        ));
        assert!(
            ast.diagnostics
                .iter()
                .any(|d| d.message.contains("name already declared in this block: T")),
            "{:?}",
            ast.diagnostics
        );
    }
    for declarations in [
        "type T = i64; guard true else { return; } type T = bool;",
        "struct T {} { enum T { Item } }",
    ] {
        let mut ast = Ast::new();
        let source = format!("fn probe() {{ {declarations} }}");
        assert!(
            parse_program(
                Path::new("guard-types.honk"),
                &source,
                &mut ast,
                &[repo.join("stdlib")]
            ),
            "{:?}",
            ast.diagnostics
        );
    }
}
