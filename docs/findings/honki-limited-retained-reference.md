# honki mishandles references retained past a limited array's shrink

`docs/design/language/05.3-limited-arrays.md`: interior references into a
limited array may survive `pop` and downward `resize`, and stay valid;
`docs/design/language/03.3-the-array-family.md` gives `.index_of(r)` as
`(addr − base) / elemsize`. With
`struct Nest { nodes: Node[..4], links: (Node&<u16>?)[..4] }`,
`var t` holding two nodes and `let l .= t.nodes[1];`, main's honki:

* rejects `t.nodes.pop(); print(f"{t.nodes.index_of(l)}");` with "cannot
  pop t while l is still used: it may hold a reference or slice into it
  (§5.1)" (§5.1 is the grow-only rule);
* accepts `t = Nest { nodes: [], links: [] }; print(f"{t.nodes.index_of(l)}");`
  and `honki run` ends "honki: stuck": `honki/run/indexing.honk` treats an
  index at or past the current length as a checker error. §5.3 does not
  say whether references survive whole assignment.

Fix: apply §5.1's liveness rule only to resizable arrays, and let
`index_of` of a limited array answer for any slot within its capacity
after a shrink. Whole assignment: say whether retained references survive
it (then the same) or not (then reject it as §5.1 does `a = ...`).
