use miette::{Diagnostic as MietteDiagnostic, SourceSpan};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Line {
    pub line: usize,
    pub file_idx: usize,
    pub col: usize,
}

impl Line {
    pub const fn new(line: usize, file_idx: usize, col: usize) -> Self {
        Self {
            line,
            file_idx,
            col,
        }
    }
}

#[derive(Error, Debug, Clone, MietteDiagnostic)]
#[error("{message}")]
pub struct Diagnostic {
    pub file_idx: usize,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub message: String,
    #[label("here")]
    pub span: Option<SourceSpan>,
}

impl Diagnostic {
    pub fn new(file_idx: usize, line: usize, col: usize, message: impl Into<String>) -> Self {
        let msg = message.into();
        Self {
            file_idx,
            line,
            col,
            end_line: line,
            end_col: col.saturating_add(1),
            message: msg,
            span: None,
        }
    }
}

#[derive(Error, Debug, Clone, MietteDiagnostic)]
#[error("{message}")]
pub struct CompileError {
    pub message: String,
    #[related]
    pub diags: Vec<Diagnostic>,
}

impl CompileError {
    pub fn from_diag(d: Diagnostic) -> Self {
        Self {
            message: d.message.clone(),
            diags: vec![d],
        }
    }
}
