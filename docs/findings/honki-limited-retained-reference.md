# `honki` mishandles references retained past a limited array's shrink

`docs/design/language/05.3-limited-arrays.md`: interior references into a
limited array may survive `pop` and downward `resize`, while
`docs/design/language/03.3-the-array-family.md` (§3.3) requires active-element
containment (`0 <= index < a.len`) on `a.index_of(r)` via `Check::range` (not
elided under §10.5 once `a` has shrunk). With `struct Nest { nodes: Node[..4],
links: (Node&<u16>?)[..4] }`, `var t` holding two nodes and `let l .=
t.nodes[1];`, `honki`:

* accepts `t.nodes.pop(); print(f"{t.nodes.index_of(l)}");` and `t = Nest {
  nodes: [], links: [] }; print(f"{t.nodes.index_of(l)}");`, and `honki run`
  ends `"honki: stuck"` instead of performing `Check::range` (`(-1, 0, 1)` /
  `(-1, 0, 0)`, effects §3.3). §5.3 also does not yet state whether interior
  references into a limited array survive whole assignment `t = ...`;
* after `fn shrink(a: i64[..8]&) { a.resize(1); }`, `let s = a[1..]` on
  `[1, 2, 3, 4]` still prints `[2, 3, 4]`, and `range_index(a, s)` performs
  `Check::range` because `s` exceeds `a.len` (§3.3); add acceptance cases
  pinning `index_of` and `range_index` after direct, indirect, and aggregate-wide
  shrinks/overwrites.
