# References to references (`T&&`, `T&?&`) and `.==` alignment with §3.8

`docs/design/language/03.8-references.md` (§3.8) now specifies that references
to references exist (`T&&`, `T&?&`) and taking `&` of a reference variable or
slot creates a reference to that slot.

Evidence: `honki/check/elementwise.honk` (`identity_ref`) and `honk0`/`honkc`
still implement the older no-ref-to-ref behavior. For `fn same(p: Cell&?&,
c: Cell&)`, `honki` silently accepts `p .== c` (comparing mismatched pointee
types `Cell&?` and `Cell`) and prints `false`, instead of rejecting it as a
type mismatch under §3.8 (`p` is a reference to a `Cell&?` slot, not a `Cell&`).

Fix: align `honk0`, `honkc`, and `honki` with §3.8's references-to-references
semantics and add acceptance cases for `T&&` / `T&?&` and `.==`.