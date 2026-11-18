# honki takes one of a value's possible roots as its exact root

`honki/check/roots.honk` (`root`, `deeper`) roots a value that may name
either of two storages (a call's reference result rooted in two
arguments, an `if`'s branches) at one of them when both are at one depth.
Judging a relative link (`docs/design/language/03.9-relative-references.md`)
against that root accepts a link that may leave its root:

```honk
fn make(first: Node&, id: i64) -> Node { Node { id: id, next: first } }
fn pick(a: Node&, b: Node&, c: bool) -> Node& { if c { a } else { b } }
// xs, ys: Node[>..]; c: bool
xs.push(make(pick(xs[0], ys[0], c), 2));
```

`honki run` (and `main`'s) prints; `honkc` rejects at the `make` call.
A local a branch rebound is already left undefined in
`honki/check/relresult.honk` (`several_roots`). Fix: carry "one of
several roots" through `root` so relative judgments abstain or require
each.
