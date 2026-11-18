# honki rejects `format` into an array declared `= []`

`docs/design/language/04.2-construction-contexts.md` (§4.2): a `var x =
[];`'s `T` "is fixed by the first mutation that supplies an element", and
`docs/design/language/12-builtins-and-stdlib.md`'s `format` "Appends the
text of `v` to `out`, any growable `u8` array". In
`tests/coverage/tcb_pending_ref_format.honk` (line 14), `s.format(...)`
on a `var s = [];` is that first mutation.

`honki check` reports "the element type of this array is not known yet
... push or append into it first, or annotate the declaration" at 14:5:
`honki/check/pending.honk` (`pend_allow`) lets only `.len`, `push` and
`append` reach a pending array.

Fix: let `format` (method or free call, as its first argument) fix `T`
as `u8`. The case's other part, a reference to the pending array, is
`docs/findings/pending-array-reference-before-element.md`.
