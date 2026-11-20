# format_rvalue_keep needs a narrowed optional field, which §3.8 does not define

`tests/errors_tc/format_rvalue_keep.honk` expects 17:56 ("storing a
reference rooted at v, which does not outlive the destination"), the
`Keep` handler keeping the temporary `print(f"{g1 + x}")` renders from
(language §3.7, `docs/design/language/03.7-strings.md`). Its `main`
reads the kept reference as `if keep.r != null { let y: i64 = keep.r;
... }`, narrowing the optional *field* `keep.r`. `honki check` stops
there first: 22:22 "expected a value of type i64, got const i64?".

§3.8 (`docs/design/language/03.8-references.md`) narrows "the optional"
tested by `if`/`!= null`, and says "Rebinding the variable un-narrows
it"; it names no rule for a field path (whether one narrows, and what
un-narrows it: a store through another reference to the holder, or a
call). No other case under `tests/` tests a field path against `null` in an
`if`, `guard` or `while`.

With the read written `let kr = keep.r; if kr != null { let y: i64 =
kr; ... }`, `honki check` reports 17:56 as the case expects.

Options: §3.8 states that a field path narrows (and what un-narrows it),
and honki implements it; or the case reads the field through a local as
above. Until then the case stays listed.
