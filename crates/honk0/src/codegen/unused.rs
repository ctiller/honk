//! Dead declarations in a finished C function: the temps and saved stack
//! marks that later rewrites left unread, and the parameters the uniform
//! signature passes but a body does not use.

use std::collections::HashMap;

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn mentions(body: &str, name: &str) -> bool {
    let bytes = body.as_bytes();
    body.match_indices(name).any(|(i, _)| {
        let before = body[..i].trim_end();
        (i == 0 || !is_ident_byte(bytes[i - 1]))
            && !before.ends_with('.')
            && !before.ends_with("->")
            && bytes.get(i + name.len()).is_none_or(|&b| !is_ident_byte(b))
    })
}

/// Marks the parameters the body never names, which the uniform signature
/// (gs_sp, destinations) and parameters the program ignores leave unread,
/// and gs_at, which release-build macros read without evaluating.
pub fn mark_unused_params(params: &str, body: &str) -> String {
    params
        .split(", ")
        .map(|piece| {
            let b = piece.as_bytes();
            let start = (0..b.len())
                .rev()
                .find(|&i| !is_ident_byte(b[i]))
                .map_or(0, |i| i + 1);
            let name = &piece[start..];
            if start == 0 || piece.contains('(') || (name != "gs_at" && mentions(body, name)) {
                piece.to_string()
            } else {
                format!("GS_UNUSED {piece}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// How often each identifier is written (`x = ...`) and otherwise named.
fn count_uses(body: &str) -> HashMap<&str, (usize, usize)> {
    let b = body.as_bytes();
    let mut uses: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut i = 0;
    while i < b.len() {
        if !(b[i].is_ascii_alphabetic() || b[i] == b'_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && is_ident_byte(b[i]) {
            i += 1;
        }
        let before = body[..start].trim_end();
        if before.ends_with('.') || before.ends_with("->") {
            continue; // A member's name, not a variable's.
        }
        let prev = before.bytes().last();
        let rest = body[i..].trim_start().as_bytes();
        let mut r = rest;
        loop {
            if let Some(m) = r.strip_prefix(b".") {
                let n = m.iter().take_while(|&&c| is_ident_byte(c)).count();
                r = m[n..].trim_ascii_start();
            } else if r.first() == Some(&b'[') {
                let mut depth = 0;
                let end = r.iter().position(|&c| {
                    depth += i32::from(c == b'[') - i32::from(c == b']');
                    depth == 0
                });
                match end {
                    Some(e) => r = r[e + 1..].trim_ascii_start(),
                    None => break,
                }
            } else {
                break;
            }
        }
        let write = r.first() == Some(&b'=')
            && r.get(1) != Some(&b'=')
            && !matches!(prev, Some(b'*' | b'&'));
        let e = uses.entry(&body[start..i]).or_default();
        if write {
            e.0 += 1;
        } else {
            e.1 += 1;
        }
    }
    uses
}

/// The declared name, whether it has an initializer, and the initializer,
/// of a line holding one simple local declaration.
fn parse_decl(line: &str) -> Option<(&str, Option<&str>, bool)> {
    const NOT_TYPES: [&str; 9] = [
        "return", "goto", "case", "else", "break", "continue", "typedef", "static", "extern",
    ];
    let t = line.trim_start().strip_suffix(';')?;
    let (lhs, init) = match t.split_once(" = ") {
        Some((l, i)) => (l, Some(i)),
        None => (t, None),
    };
    let lhs = lhs.find('[').map_or(lhs, |i| &lhs[..i]);
    if !lhs
        .bytes()
        .all(|c| is_ident_byte(c) || c == b' ' || c == b'*')
    {
        return None;
    }
    let sp = lhs.rfind([' ', '*'])?;
    let (ty, name) = (lhs[..sp].trim(), &lhs[sp + 1..]);
    let first = ty.split([' ', '*']).next()?;
    if name.is_empty() || first.is_empty() || NOT_TYPES.contains(&first) || first.starts_with("GS_")
    {
        return None;
    }
    let mut depth = 0i32;
    for c in init.unwrap_or("").bytes() {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => return None,
            _ => {}
        }
    }
    Some((name, init, lhs.as_bytes()[sp] == b'*'))
}

/// Whether `line` is a label (`L<n>:;`) no `goto` in `body` names: a
/// branch folded on a constant emits none to its false label.
fn unused_label(line: &str, body: &str) -> bool {
    let Some(name) = line.trim().strip_suffix(":;") else {
        return false;
    };
    let digits = name.strip_prefix('L').unwrap_or("");
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !body.contains(&format!("goto {name};"))
}

/// Drops the declarations nothing reads where that changes nothing (no
/// initializer, or a saved stack mark) and the labels nothing jumps to,
/// and marks the rest unused.
pub fn prune_dead_locals(body: &str) -> String {
    let uses = count_uses(body);
    let mut out = String::with_capacity(body.len());
    for line in body.split_inclusive('\n') {
        if unused_label(line, body) {
            continue;
        }
        let decl = parse_decl(line.trim_end_matches('\n'));
        let Some((name, init, ptr)) = decl else {
            out.push_str(line);
            continue;
        };
        let (writes, others) = uses[name];
        let own_other = usize::from(init.is_none() || ptr);
        let own_write = usize::from(init.is_some() && !ptr);
        let reads = others - own_other;
        if reads > 0 {
            out.push_str(line);
        } else if writes == own_write && init.is_none_or(|i| i.ends_with("->top")) {
            continue;
        } else {
            let ind = line.len() - line.trim_start().len();
            out.push_str(&line[..ind]);
            out.push_str("GS_UNUSED ");
            out.push_str(&line[ind..]);
        }
    }
    out
}

/// For a function none of whose paths return (every one ends in a call that
/// does not, or recurses without end), the body without its placeholder
/// return, so the function can be declared as the C compiler should see it.
pub fn without_return(body: &str) -> Option<&str> {
    let trimmed = body.trim_end_matches('\n');
    let mut lines = trimmed.rsplitn(3, '\n');
    let (ret, decl, rest) = (lines.next()?, lines.next()?, lines.next()?);
    let last = rest.rsplit('\n').next()?;
    let ends_unreachable = last.trim_start().starts_with("GS_UNREACHABLE(");
    let placeholder = ret.trim_start().starts_with("return ") && decl.ends_with(" = {0};");
    (ends_unreachable && placeholder && !mentions(rest, "return")).then_some(rest)
}
