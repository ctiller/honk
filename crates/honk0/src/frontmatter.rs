use std::time::Duration;

use chumsky::prelude::*;

pub const TIMEOUT_TABLE: &[(&str, Duration)] = &[
    ("short", Duration::from_secs(5)),
    ("moderate", Duration::from_secs(30)),
    ("long", Duration::from_secs(120)),
    ("eternal", Duration::from_secs(3600)),
];

pub fn lookup_timeout(name: &str) -> Option<Duration> {
    TIMEOUT_TABLE
        .iter()
        .find(|&&(k, _)| k == name)
        .map(|&(_, d)| d)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frontmatter {
    pub present: bool,
    pub specs: Vec<String>,
    pub expect: Option<String>,
    pub stdout: Option<String>,
    pub wrong_stdout: Option<String>,
    pub stderr: Option<String>,
    pub wrong_stderr: Option<String>,
    pub exit: Option<i64>,
    pub wrong_exit: Option<i64>,
    pub counterpart: Option<String>,
    pub phase: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub message: Option<String>,
    pub timeout: Option<String>,
    /// A tool case's command line after the tool's name (testing.md).
    pub command: Option<Vec<String>>,
    /// A tool case's files, repository paths copied beside it.
    pub files: Option<Vec<String>>,
    /// The files a tool case's command makes, and a set it must not.
    pub writes: Option<Vec<String>>,
    pub wrong_writes: Option<Vec<String>>,
    /// A tool case's standard input.
    pub stdin: Option<String>,
    /// Keys this parser does not know; an acceptance case may have none.
    pub unknown: Vec<String>,
    pub body_offset: usize,
    pub body_line: usize,
}

/// The keys only a tool case may have (testing.md).
pub const TOOL_KEYS: &[&str] = &["command", "files", "writes", "wrong_writes", "stdin"];

impl Frontmatter {
    /// The tool-case keys this frontmatter has.
    pub fn tool_keys(&self) -> Vec<&'static str> {
        let has = [
            self.command.is_some(),
            self.files.is_some(),
            self.writes.is_some(),
            self.wrong_writes.is_some(),
            self.stdin.is_some(),
        ];
        TOOL_KEYS
            .iter()
            .zip(has)
            .filter_map(|(k, h)| h.then_some(*k))
            .collect()
    }

    pub fn timeout_duration(&self) -> Duration {
        self.timeout
            .as_deref()
            .and_then(lookup_timeout)
            .unwrap_or(TIMEOUT_TABLE[0].1)
    }
}

#[derive(Debug, Clone)]
enum Value {
    Str(String),
    Int(i64),
    List(Vec<String>),
}

fn parse_raw_string(raw: &str) -> Result<String, String> {
    let mut leading_ws = true;
    let mut has_nl = false;
    let mut nl_pos = None;
    for (i, c) in raw.char_indices() {
        if c == ' ' || c == '\t' || c == '\r' {
            continue;
        }
        if c == '\n' {
            has_nl = true;
            nl_pos = Some(i);
            break;
        }
        leading_ws = false;
        break;
    }

    if !has_nl || !leading_ws {
        if raw.contains('\n') {
            return Err(
                "a multi-line string's text starts on the line after its opening \"\"\"".into(),
            );
        }
        return Ok(raw.to_string());
    }

    let first_line_start = nl_pos.unwrap() + 1;
    let rest = &raw[first_line_start..];
    let (content, margin) = match rest.rfind('\n') {
        Some(last_nl) => (&rest[..last_nl], &rest[last_nl + 1..]),
        None => ("", rest),
    };

    if margin.chars().any(|c| c != ' ' && c != '\t') {
        return Err(
            "only indentation may come before the closing \"\"\" of a multi-line string".into(),
        );
    }

    let mut result = String::new();
    let lines = content.split('\n');
    let mut first = true;
    for mut line in lines {
        if line.ends_with('\r') {
            line = &line[..line.len() - 1];
        }
        if !first {
            result.push('\n');
        }
        first = false;

        if let Some(stripped) = line.strip_prefix(margin) {
            result.push_str(stripped);
        } else if line.chars().any(|c| c != ' ' && c != '\t') {
            return Err(
                "a line of a multi-line string must start with the indentation of its closing \"\"\""
                    .into(),
            );
        }
    }
    Ok(result)
}

fn frontmatter_parser<'a>()
-> impl Parser<'a, &'a str, Vec<(String, Value)>, extra::Err<Rich<'a, char>>> {
    let comment = just('#').then(none_of("\n\r").repeated()).ignored();

    let ws_or_comment = choice((
        any().filter(|c: &char| c.is_whitespace()).ignored(),
        comment,
    ))
    .repeated()
    .ignored();

    let raw_str = just("\"\"\"")
        .ignore_then(any().and_is(just("\"\"\"").not()).repeated().to_slice())
        .then_ignore(just("\"\"\""))
        .try_map(|raw: &str, span| parse_raw_string(raw).map_err(|e| Rich::custom(span, e)));

    let escape = just('\\').ignore_then(choice((
        just('n').to(b'\n'),
        just('t').to(b'\t'),
        just('r').to(b'\r'),
        just('0').to(b'\0'),
        just('\\').to(b'\\'),
        just('"').to(b'"'),
        just('\'').to(b'\''),
        just('x').ignore_then(
            any()
                .filter(|c: &char| c.is_ascii_hexdigit())
                .then(any().filter(|c: &char| c.is_ascii_hexdigit()))
                .map(|(c1, c2): (char, char)| {
                    let h1 = c1.to_digit(16).unwrap() as u8;
                    let h2 = c2.to_digit(16).unwrap() as u8;
                    (h1 << 4) | h2
                }),
        ),
    )));

    let char_byte = none_of("\\\"\n\r").map(|c: char| {
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        s.as_bytes().to_vec()
    });

    let string_byte = choice((escape.map(|b| vec![b]), char_byte));

    let reg_str = string_byte
        .repeated()
        .collect::<Vec<Vec<u8>>>()
        .delimited_by(just('"'), just('"'))
        .map(|chunks| {
            let bytes: Vec<u8> = chunks.into_iter().flatten().collect();
            String::from_utf8_lossy(&bytes).into_owned()
        });

    let str_val = raw_str.or(reg_str);

    let int_val = just('-')
        .or_not()
        .then(
            any()
                .filter(|c: &char| c.is_ascii_digit())
                .repeated()
                .at_least(1),
        )
        .to_slice()
        .try_map(|s: &str, span| {
            s.parse::<i64>()
                .map_err(|e| Rich::custom(span, e.to_string()))
        });

    let list_val = str_val
        .padded_by(ws_or_comment)
        .separated_by(just(',').padded_by(ws_or_comment))
        .allow_trailing()
        .collect::<Vec<String>>()
        .delimited_by(just('['), just(']'));

    let key = any()
        .filter(|c: &char| c.is_ascii_alphabetic() || *c == '_')
        .then(
            any()
                .filter(|c: &char| c.is_ascii_alphanumeric() || *c == '_')
                .repeated(),
        )
        .to_slice()
        .map(ToString::to_string);

    let val = choice((
        str_val.map(Value::Str),
        int_val.map(Value::Int),
        list_val.map(Value::List),
        key.map(Value::Str),
    ));

    let entry = key
        .then_ignore(ws_or_comment)
        .then_ignore(just(':'))
        .then_ignore(ws_or_comment)
        .then(val)
        .then_ignore(ws_or_comment)
        .then_ignore(one_of(",;").padded_by(ws_or_comment).or_not())
        .padded_by(ws_or_comment);

    ws_or_comment
        .ignore_then(entry.repeated().collect::<Vec<(String, Value)>>())
        .then_ignore(ws_or_comment)
        .then_ignore(end())
}

pub fn split_frontmatter(src: &str) -> Result<Frontmatter, String> {
    let (src_no_bom, bom_len) = if let Some(stripped) = src.strip_prefix('\u{FEFF}') {
        (stripped, '\u{FEFF}'.len_utf8())
    } else {
        (src, 0)
    };

    let (rest, open_len) = if let Some(r) = src_no_bom.strip_prefix("---\r\n") {
        (r, 5)
    } else if let Some(r) = src_no_bom.strip_prefix("---\n") {
        (r, 4)
    } else {
        // The body starts after the byte-order mark (language §2).
        return Ok(Frontmatter {
            present: false,
            body_offset: bom_len,
            body_line: 1,
            ..Default::default()
        });
    };

    let bytes = rest.as_bytes();
    let mut i = 0;
    let mut closing_info = None;

    if rest.starts_with("---\r\n") {
        closing_info = Some((0, 5));
    } else if rest.starts_with("---\n") {
        closing_info = Some((0, 4));
    } else if rest == "---" {
        closing_info = Some((0, 3));
    } else {
        while i < bytes.len() {
            if bytes[i..].starts_with(b"\"\"\"") {
                i += 3;
                while i + 2 < bytes.len() && !bytes[i..].starts_with(b"\"\"\"") {
                    i += 1;
                }
                if i + 2 < bytes.len() {
                    i += 3;
                }
            } else if bytes[i] == b'"' {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\n' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                }
            } else if bytes[i] == b'\n' {
                let after_nl = i + 1;
                if bytes[after_nl..].starts_with(b"---") {
                    let after_dashes = after_nl + 3;
                    if after_dashes == bytes.len() {
                        closing_info = Some((i, after_dashes));
                        break;
                    } else if bytes[after_dashes..].starts_with(b"\r\n") {
                        closing_info = Some((i, after_dashes + 2));
                        break;
                    } else if bytes[after_dashes..].starts_with(b"\n") {
                        closing_info = Some((i, after_dashes + 1));
                        break;
                    }
                }
                i += 1;
            } else {
                i += 1;
            }
        }
    }

    let (fm_end, end_in_rest) = closing_info
        .ok_or_else(|| "unclosed frontmatter block: missing closing ---".to_string())?;

    let fm_content = &rest[..fm_end];
    let body_offset = bom_len + open_len + end_in_rest;
    let body_line = src.as_bytes()[..body_offset]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1;

    let entries = frontmatter_parser()
        .parse(fm_content)
        .into_result()
        .map_err(|errs| format!("frontmatter parse error: {errs:?}"))?;

    let mut fm = Frontmatter {
        present: true,
        body_offset,
        body_line,
        ..Default::default()
    };

    for (k, v) in entries {
        match (k.as_str(), v) {
            ("spec", Value::List(l)) => fm.specs.extend(l),
            ("expect", Value::Str(s)) => fm.expect = Some(s),
            ("stdout", Value::Str(s)) => fm.stdout = Some(s),
            ("wrong_stdout", Value::Str(s)) => fm.wrong_stdout = Some(s),
            ("stderr", Value::Str(s)) => fm.stderr = Some(s),
            ("wrong_stderr", Value::Str(s)) => fm.wrong_stderr = Some(s),
            ("exit", Value::Int(i)) => fm.exit = Some(i),
            ("wrong_exit", Value::Int(i)) => fm.wrong_exit = Some(i),
            ("counterpart", Value::Str(s)) => fm.counterpart = Some(s),
            ("phase", Value::Str(s)) => fm.phase = Some(s),
            ("line", Value::Int(i)) => fm.line = Some(i as usize),
            ("column", Value::Int(i)) => fm.column = Some(i as usize),
            ("message", Value::Str(s)) => fm.message = Some(s),
            ("command", Value::List(l)) => fm.command = Some(l),
            ("files", Value::List(l)) => fm.files = Some(l),
            ("writes", Value::List(l)) => fm.writes = Some(l),
            ("wrong_writes", Value::List(l)) => fm.wrong_writes = Some(l),
            ("stdin", Value::Str(s)) => fm.stdin = Some(s),
            // A proof-phase case's witness and instance are for honki;
            // compilers ignore them,
            // and a case's tape (targets §5.5)
            ("witness" | "instance" | "tape", Value::Str(_)) => {}
            ("timeout", Value::Str(s)) => {
                if lookup_timeout(&s).is_none() {
                    return Err(format!(
                        "invalid frontmatter timeout {s:?}; expected \"short\", \"moderate\", \"long\", or \"eternal\""
                    ));
                }
                fm.timeout = Some(s);
            }
            (
                "spec" | "expect" | "stdout" | "wrong_stdout" | "stderr" | "wrong_stderr" | "exit"
                | "wrong_exit" | "counterpart" | "phase" | "line" | "column" | "message"
                | "timeout" | "command" | "files" | "writes" | "wrong_writes" | "stdin" | "witness"
                | "instance" | "tape",
                _,
            ) => return Err(format!("frontmatter key {k} has the wrong type")),
            _ => fm.unknown.push(k),
        }
    }

    Ok(fm)
}
