# honki keeps one root for a struct literal pushed into a holder

`tops.push(Top { a: mine, b: theirs })` records `tops` with the literal's
deepest root only (`root` of a struct literal in
`honki/check/roots.honk`, then `root_container_at`), not each field's.
Language §9.5 read-back rule 2 tracks "all stores into `C`", so a holder
read back out of `tops` may lead to `mine` or `theirs`. Observed with
`struct Top { a: Cell[>..<]&, b: Cell[>..<]& }` and `copy_of(t: Top) -> Top
{ t }`:

* `loc.push(copy_of(tops[0]).b[0])` is rejected (rightly, §5.2) as
  "storing a reference into mine", though `.b[0]` lies in `theirs`.
* With `a: Cell[>..]&` (`mine` a grow-only array) the same push is
  accepted, and `theirs.pop(); theirs.push(Cell { v: 9 }); print(f"{loc[0].v}")`
  prints `9` under `honki run`: the kept reference sees the reused slot.
  The build of main behaves the same.

Fix: root a holder at every reference or view field of a pushed literal
(as `lit_roots` in `honki/check/lend.honk` does for a binding), and name
the grow-shrink array the read's field path leads to; add a reject case
for the second program.
