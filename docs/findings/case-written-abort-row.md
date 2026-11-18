# A written row naming Abort

`docs/design/03-effects-and-lowering.md` §3.1 says the implicit `Check` and
`Abort` "are always permitted and are omitted from written rows", which
reads as either a convention or a rule: is `fn p(n: i64) -> i64 / { Abort }`
valid? No row in `tests/`, `stdlib/`, `honki/` or `honkc/` names `Abort` or
`Check`. `honki/check/rows.honk` `judge_initializers` skips Check and Abort
uses (they are judged where an initializer's evaluation reaches them,
§11.1), which matters only for such a written row:
`tests/globals/global_init_abort_row_ok.honk` calls a `p` with no row.

Fix (undecided): say whether naming them in a row is allowed (redundant)
or an error; if allowed, add a case calling `p / { Abort }` from an
initializer; if an error, add a reject case for the written row.
