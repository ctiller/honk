# honki lets `clear` shrink a capability member's `append` result

`docs/design/language/09.6-borrow-rights.md` (§9.6): `append` grants
growing a resizable array, and only `excl` grants "every shrink of a
resizable array (`pop`, `pop_n`, `clear`, ...)".

With `capability Pool { fn cells() -> append Cell[>..]&; }` and `handler
Arena(var cells: Cell[>..]) for Pool { fn cells() { cells } }`, inside
`with Arena([Cell { v: 1 }, Cell { v: 2 }])`:

* `Pool::cells().clear(); print(f"{Pool::cells().len}");` is accepted
  and prints `0`;
* `let c .= Pool::cells(); c.clear();` is rejected at the `clear`,
  "shrinking c needs the excl right (§9.6)", as is `xs.clear()` on a
  parameter `xs: append i64[>..]&`.

So the right of a member's reference result is not judged where the
result is shrunk directly (the shrink of handler state is recorded in
`honki/check/capstate.honk`). No reject case shrinks a member's `append` result
directly; one is needed before honki changes.

Fix: judge a shrink through a call's reference result against the
right its declared result type grants.
