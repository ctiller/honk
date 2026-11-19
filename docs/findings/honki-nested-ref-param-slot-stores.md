# honki misses stores through a nested function's reference parameter

Language §3.8 (`docs/design/language/03.8-references.md`: assigning
through a reference assigns what it names), §7.5 and §5.1 rule 4 make a
nested function's store through its reference parameter a store into
the caller's slot it names. honki accepts these reject cases, each of
which stores a view through such a parameter and then frees what it
views while the slot is used:

* `tests/errors_tc/store_source_nested_slot.honk`: `fn put(p: u8[:]&,
  b: Box&) { b.s = p[0..1]; }` nested in main, `put(s, bx)`; the same
  `put` declared at top level is rejected at the clear (26:5).
* `slice_ref_store_captured_later.honk`: nested `set(p: u8[:]&)` assigns
  `p = g[..]`, then clears `g` while `t` (one slot `p` may name) is
  printed.
* `slice_ref_store_captured_parent.honk`: `inner()`, nested in nested
  `f(p: u8[:]&)`, assigns `p = b[..]`; `f` then clears `b` and prints
  `s`, the slot `p` names.
* `slice_view_alias_classes.honk`: nested `g(pp)` calls `f(pp, s,
  b[..])`, whose `p = o` may land in the slot `q` reads (both name
  main's `s`).

`honki/check/storesum.honk` (`apply_summary`) returns for a nested
callee (`fi.outer >= 0`), and the nested-body scan (`apply_nested`)
follows captured names, not reference parameters. Candidate fix: map a
nested function's stores through its reference parameters to the
argument's slot at each call, as top-level summaries are mapped, and
judge a shrink inside it against what its parameters may name.
