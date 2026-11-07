use miette::{Diagnostic as MietteDiagnostic, SourceSpan};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Line {
    pub line: usize,
    pub file_idx: usize,
    pub col: usize,
}

/// The byte offset in `line` of 1-based column `col`, columns counting
/// Unicode scalar values (tools §7.2); `line.len()` just past its end.
pub fn byte_of_col(line: &str, col: usize) -> Option<usize> {
    let k = col.checked_sub(1)?;
    line.char_indices()
        .map(|(b, _)| b)
        .chain(std::iter::once(line.len()))
        .nth(k)
}

/// The 1-based column of byte offset `byte` in `line`.
pub fn col_of_byte(line: &str, byte: usize) -> usize {
    1 + line
        .as_bytes()
        .iter()
        .take(byte)
        .filter(|&&b| b & 0xC0 != 0x80)
        .count()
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagLoc {
    pub file_idx: isize,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

impl Default for DiagLoc {
    fn default() -> Self {
        Self {
            file_idx: -1,
            line: 0,
            col: 0,
            end_line: 0,
            end_col: 0,
        }
    }
}

impl From<Line> for DiagLoc {
    fn from(l: Line) -> Self {
        Self {
            file_idx: if l.line == 0 && l.col == 0 && l.file_idx == 0 {
                -1
            } else {
                l.file_idx as isize
            },
            line: l.line,
            col: l.col,
            end_line: l.line,
            end_col: if l.col > 0 { l.col + 1 } else { 0 },
        }
    }
}

impl From<(Line, Line)> for DiagLoc {
    fn from((start, end): (Line, Line)) -> Self {
        let mut loc = Self::from(start);
        if end.file_idx == start.file_idx
            && end.line >= start.line
            && (end.line > start.line || end.col > start.col)
        {
            loc.end_line = end.line;
            loc.end_col = end.col;
        }
        loc
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagRelated {
    pub loc: DiagLoc,
    pub message: String,
}

#[derive(Error, Debug, Clone, MietteDiagnostic, Default)]
#[error("{message}")]
pub struct Diagnostic {
    pub warning: bool,
    pub file_idx: usize,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub message: String,
    pub related: Vec<DiagRelated>,
    pub text: String,
    #[label("here")]
    pub span: Option<SourceSpan>,
}

impl Diagnostic {
    pub fn new(file_idx: usize, line: usize, col: usize, message: impl Into<String>) -> Self {
        let msg = message.into();
        Self {
            warning: false,
            file_idx,
            line,
            col,
            end_line: line,
            end_col: col.saturating_add(1),
            message: msg,
            related: Vec::new(),
            text: String::new(),
            span: None,
        }
    }

    pub fn from_loc(loc: DiagLoc, message: String, related: Vec<DiagRelated>) -> Self {
        Self {
            warning: false,
            file_idx: if loc.file_idx >= 0 {
                loc.file_idx as usize
            } else {
                usize::MAX
            },
            line: loc.line,
            col: loc.col,
            end_line: loc.end_line,
            end_col: loc.end_col,
            message,
            related,
            text: String::new(),
            span: None,
        }
    }

    pub fn loc(&self) -> DiagLoc {
        DiagLoc {
            file_idx: if self.file_idx == usize::MAX {
                -1
            } else {
                self.file_idx as isize
            },
            line: self.line,
            col: self.col,
            end_line: self.end_line,
            end_col: self.end_col,
        }
    }

    pub fn set_loc(&mut self, loc: DiagLoc) {
        self.file_idx = if loc.file_idx >= 0 {
            loc.file_idx as usize
        } else {
            usize::MAX
        };
        self.line = loc.line;
        self.col = loc.col;
        self.end_line = loc.end_line;
        self.end_col = loc.end_col;
    }
}

pub fn render_diagnostic(
    d: &Diagnostic,
    filename: &str,
    source: Option<&str>,
    caret: bool,
) -> String {
    let mut s = String::new();
    if !filename.is_empty() {
        s.push_str(filename);
        s.push(':');
        s.push_str(&d.line.to_string());
        s.push_str(": ");
    }
    s.push_str(if d.warning { "warning: " } else { "error: " });
    s.push_str(&d.message);
    if !filename.is_empty()
        && d.line > 0
        && let Some(src) = source
        && let Some(line_str) = src.lines().nth(d.line - 1)
    {
        let line_clean = line_str.trim_end_matches('\r');
        s.push('\n');
        s.push_str(line_clean);
        if caret && d.col > 0 && d.col - 1 <= line_clean.chars().count() {
            s.push('\n');
            for c in line_clean.chars().take(d.col - 1) {
                s.push(if c == '\t' { '\t' } else { ' ' });
            }
            s.push('^');
        }
    }
    for r in &d.related {
        s.push_str("\n  ");
        s.push_str(&r.message);
    }
    s
}

pub fn fmt_f64(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    let sci = format!("{v:e}");
    let Some(e_pos) = sci.find('e') else {
        return sci;
    };
    let mut dig = String::new();
    for ch in sci[..e_pos].chars() {
        if ch != '-' && ch != '.' {
            dig.push(ch);
        }
    }
    let n = dig.len() as i32;
    let x: i32 = sci[e_pos + 1..].parse().unwrap_or(0);
    if x < -4 || x >= n.max(15) {
        let mut s = sci[..e_pos + 1].to_string();
        if x >= 0 {
            s.push('+');
        } else {
            s.push('-');
        }
        let ax = x.abs();
        if ax < 10 {
            s.push('0');
        }
        s.push_str(&ax.to_string());
        return s;
    }
    let mut s = String::new();
    if sci.starts_with('-') {
        s.push('-');
    }
    if x < 0 {
        s.push_str("0.");
        for _ in 0..(-x - 1) {
            s.push('0');
        }
        s.push_str(&dig);
        return s;
    }
    let split = (x + 1) as usize;
    if split <= dig.len() {
        s.push_str(&dig[..split]);
    } else {
        s.push_str(&dig);
        for _ in 0..(split - dig.len()) {
            s.push('0');
        }
    }
    s.push('.');
    if dig.len() > split {
        s.push_str(&dig[split..]);
    } else {
        s.push('0');
    }
    s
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
            message: if d.text.is_empty() {
                d.message.clone()
            } else {
                d.text.clone()
            },
            diags: vec![d],
        }
    }
}
