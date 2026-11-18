# honki judges a direct relative store between parameters at the declaration

Parameters inherit roots from each call site
(`docs/design/language/09.2-roots-and-depth-check.md`).
`honki/check/relref.honk` (`rel_root`) rejects a literal stored through
one parameter that links another's storage, whatever the calls pass:

```honk
struct Node { id: i64, next: Node&<u32>? }
fn put(a: Node[>..]&, b: Node[>..]&) { a.push(Node { id: 2, next: b[0] }); }
fn app<{F}>(xs: Node[>..]&, ys: Node[>..]&) { F(xs, ys); }
// xs: Node[>..]
put(xs, xs);
app(xs, xs) { a, b => a.push(Node { id: 2, next: b[0] }); };
```

`honki` (as `main`'s): `this reference is rooted at b` at the link;
`honkc` prints. The same link built by a call's result
(`a.push(make(b[0], 2))`) is judged at each call
(`honki/check/relresult.honk`) and accepted.

A link rebound through a variant reference is judged the same way: with
`enum S { Nil, Cons { v: u8, next: S..&<u16>? } }`, `fn link(c: S.Cons&,
t: S..&) { c.next .= t; }` called with a `t` from `c`'s own array gets
`this reference is rooted at t` in `honki`, where `honk0` and `honkc` run
it (they reject the declaration alone, as `honki` does).

Fix: judge a direct store's link against its location per call, as a
result's is.
