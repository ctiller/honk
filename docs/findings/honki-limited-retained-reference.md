# honki mishandles references retained past a limited array's shrink

`docs/design/language/05.3-limited-arrays.md`: interior references into a
limited array may survive `pop` and downward `resize`, and stay valid;
`docs/design/language/03.3-the-array-family.md` gives `.index_of(r)` as
`(addr − base) / elemsize`. With
`struct Nest { nodes: Node[..4], links: (Node&<u16>?)[..4] }`,
`var t` holding two nodes and `let l .= t.nodes[1];`, main's honki:

* rejects `t.nodes.pop(); print(f"{t.nodes.index_of(l)}");` with "cannot
  pop t while l is still used: it may hold a reference or slice into it
  (§5.1)" (§5.1 is the grow-only rule), and rejects
  `tests/runtime/trim_memory.honk` at 25:33 the same way ("cannot resize
  limited while retained is still used");
* accepts `t = Nest { nodes: [], links: [] }; print(f"{t.nodes.index_of(l)}");`
  and `honki run` ends "honki: stuck": `honki/run/indexing.honk` treats an
  index at or past the current length as a checker error. §5.3 does not
  say whether references survive whole assignment;
* after `fn shrink(a: i64[..8]&) { a.resize(1); }` (accepted through a
  call), `let s = a[1..]` on `[1, 2, 3, 4]` still prints `[2, 3, 4]`, but
  `range_index(a, s)` aborts "range_index: the slice is not within the
  array". §3.3's "full containment" does not say whether it is within
  `a`'s length or its capacity.

Fix: apply §5.1's liveness rule only to resizable arrays, and let
`index_of` of a limited array answer for any slot within its capacity
after a shrink. `range_index`: settle containment (length, so the abort
stands, or capacity, so it returns 1). Whole assignment: say whether
retained references survive it (then the same) or not (then reject it
as §5.1 does `a = ...`). Each needs a case; `trim_memory` then also
needs fuel (`docs/findings/cases-fuel-without-timeout.md`).
