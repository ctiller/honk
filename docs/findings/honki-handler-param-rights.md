# Handler parameters' inferred rights go unchecked against with arguments

`docs/design/03.7-capability-instances.md` gives a handler parameter
written without a right (`handler Record(seen: i64[>..]&) for Log`) the
right a function parameter's would have: inferred, so its specialization is
the right the `with Record(...)` argument grants, capped at append
(`docs/design/language/09.7-inferred-and-declared-rights.md`).

`honki/check/effects.honk` binds such a parameter as append in every member
body (`rterms.honk` terms), and nothing judges a member's growth through it
against the installing `with`'s argument, so a write-only argument
(`with Record(holder.xs)` for `xs: i64[>..]&`) whose member pushes is
accepted.

Fix: record a handler parameter's needed growth as a function parameter's
is (an `rob` record on an encoded handler parameter) and a `with`'s
arguments as lends to it (`rln`), judged by `judge_rights`.
