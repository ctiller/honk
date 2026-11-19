# honki mishandles references retained past a limited array's shrink

`docs/design/language/05.3-limited-arrays.md`: interior references into a
limited array may survive `pop` and downward `resize`, and stay valid;
`docs/design/language/03.3-the-array-family.md` gives `.index_of(r)` as
`(addr − base) / elemsize`. With
`struct Nest { nodes: Node[..4], links: (Node&<u16>?)[..4] }`,
`var t` holding two nodes and `let l .= t.nodes[1];`, honki:

* accepts `t.nodes.pop(); print(f"{t.nodes.index_of(l)}");` and
  `t = Nest { nodes: [], links: [] }; print(f"{t.nodes.index_of(l)}");`,
  and `honki run` ends "honki: stuck" on each: `honki/run/indexing.honk`
  treats an index at or past the current length as a checker error.
  §5.3 does not say whether references survive whole assignment;
* after `fn shrink(a: i64[..8]&) { a.resize(1); }` (accepted through a
  call), `let s = a[1..]` on `[1, 2, 3, 4]` still prints `[2, 3, 4]`, but
  `range_index(a, s)` aborts "range_index: the slice is not within the
  array". §3.3's "full containment" does not say whether it is within
  `a`'s length or its capacity.

Fix: let `index_of` of a limited array answer for any slot within its
capacity after a shrink (the first program prints `1`). `range_index`:
settle containment (length, so the abort stands, or capacity, so it
returns 1). Whole assignment: say whether retained references survive it
(then the same) or not (then reject it as §5.1 does `a = ...`). Each
needs a case.
