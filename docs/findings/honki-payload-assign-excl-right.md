# honki assigns a variant payload owning a grow-shrink array without excl

Language §5.2 (`docs/design/language/05.2-grow-shrink-arrays.md`) and §4.4:
assigning a place whole frees the grow-shrink array it holds, a shrink,
which needs the excl right (§9.6). With `enum Value { A { items:
i64[>..<] }, B { n: i64 } }` and `struct W { n: i64, v: Value.A }`, `fn
reset(w: W&) { w.v = Value.A { items: [5] }; }` is accepted by `honki
check`; the same with `struct V { items: i64[>..<] }` in place of
`Value.A` is rejected at 3:19, "shrinking w.v needs the excl right".

`honki/check/rebind.honk` (`check_assign_value`) notes the whole
assignment as a shrink when the value owns a resizable array in a field
or an ADT payload (`frees_resizable`), but its excl-right check uses
`owns_resizable` (`honki/check/lend.honk`), which looks into struct
fields only.

Fix: use `frees_resizable` for that check too. The variant program then
needs a reject case at `w.v = ...` (none exists).
