//! The wording of a shrink conflict found among the live views of an array.

/// `head` is what the operation says it does, `cannot {op} {array}`; a call
/// reads `cannot call f, which shrinks X`, and is worded as the spec has it:
/// `cannot call f: it shrinks X while V is still used, and V may refer into
/// X`. Any other operation reads `{head} while V is still used: it may refer
/// into X`.
pub fn shrink_conflict(head: &str, v: &str, target: &str) -> String {
    if let Some(rest) = head.strip_prefix("cannot call ")
        && let Some((name, what)) = rest.split_once(", which ")
        && let Some((verb, array)) = what
            .strip_prefix("may shrink ")
            .map(|t| ("may shrink", t))
            .or_else(|| what.strip_prefix("shrinks ").map(|t| ("shrinks", t)))
    {
        return format!(
            "cannot call {name}: it {verb} {array} while {v} is still used, and {v} may refer into {array}"
        );
    }
    format!("{head} while {v} is still used: it may refer into {target}")
}
