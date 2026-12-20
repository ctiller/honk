# `honki` rejects a long-distance return carrying a capture of a dynamic caller's local

In `honki/check/carried_from.honk` (`upval_scope_ok`), a captured variable in a
long-distance return (`return ... from f`) is accepted only when its owner is a
lexical ancestor of `f`, a parameter of `f`, or static data. When a nested
function inside `main` captures `main`'s local `x` and returns `Holder { r: x }`
from a top-level target `f` (generic, such as `stdlib/exception.honk`'s
`handler`, or non-generic) called by `main`, `x` outlives `f` per
`docs/design/language/07.9-return-from.md` (§7.9) and
`docs/design/language/09.1-outlives-rule.md` (§9.1).

Evidence: `honk0 run` accepts and prints `7` for both `exception::try<Holder>`
and a top-level non-generic `handler<{Body}>() -> Holder[]` whose body is a
nested function in `main` returning `Holder { r: x }`, while `honki check`
rejects both with `a reference carried by a long-distance return outlives the
variable owning its target`.

Fix: in `honki/check/carried_from.honk` (and `honki/check/indexing.honk`),
allow a captured variable whose owning frame is an active caller enclosing the
target `f` on every call path reaching the return.
