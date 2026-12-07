use crate::ast::{Ast, FnId, NodeId, Package};
use crate::diag::Diagnostic;
use crate::frontmatter::split_frontmatter;
use crate::lexer::Lexer;
use crate::parser::Parser;

/// Inputs to a cycle-discovery replay, without retaining the parsed node arena.
/// Imported files and generated program handlers keep their original bytes and
/// load order; replay never reads the filesystem or resolves imports again.
pub struct SourceReplay {
    sources: Vec<(String, String)>,
    file_pkg: Vec<usize>,
    packages: Vec<Package>,
    prelude_file: Option<usize>,
    synthetic: Option<String>,
    synthetic_file: Option<usize>,
    globals: Vec<NodeId>,
    warnings: Vec<Diagnostic>,
    skipped: Vec<(FnId, bool, bool)>,
}

impl SourceReplay {
    pub fn capture(ast: &Ast) -> Self {
        assert!(ast.diagnostics.is_empty());
        Self {
            sources: ast.sources.clone(),
            file_pkg: ast.file_pkg.clone(),
            packages: ast.packages.clone(),
            prelude_file: ast.prelude_file,
            synthetic: ast.surface.synthetic.clone(),
            synthetic_file: ast.surface.synthetic_file,
            globals: ast.globals.clone(),
            warnings: ast.warnings.clone(),
            skipped: ast
                .functions
                .iter()
                .enumerate()
                .filter_map(|(i, f)| {
                    (f.broken || f.broken_sig).then_some((i, f.broken, f.broken_sig))
                })
                .collect(),
        }
    }

    pub fn restore(&self, ast: &mut Ast) {
        // Release specialized bodies before constructing their replacement.
        *ast = Ast::new();
        ast.file_pkg = self.file_pkg.clone();
        ast.packages = self.packages.clone();
        ast.prelude_file = self.prelude_file;
        ast.surface.synthetic = self.synthetic.clone();
        ast.surface.synthetic_file = self.synthetic_file;
        for (file_idx, source) in self.sources.iter().enumerate() {
            ast.sources.push(source.clone());
            let fm = split_frontmatter(&source.1).expect("previously parsed frontmatter");
            let lex = Lexer::new(&source.1, file_idx, fm.body_offset, fm.body_line, ast);
            Parser::new(lex, ast, file_idx).parse_top();
        }
        // The loader orders global initialization by import dependencies.
        // Node identities are recreated by parsing the same files in order.
        let mut globals = ast.globals.clone();
        let mut expected = self.globals.clone();
        globals.sort_unstable();
        expected.sort_unstable();
        assert_eq!(globals, expected, "parse replay changed global identities");
        ast.globals.clone_from(&self.globals);
        assert!(super::finish_parse(ast), "parse replay changed validity");
        ast.warnings.clone_from(&self.warnings);
        for &(f, broken, broken_sig) in &self.skipped {
            ast.functions[f].broken = broken;
            ast.functions[f].broken_sig = broken_sig;
        }
    }
}
