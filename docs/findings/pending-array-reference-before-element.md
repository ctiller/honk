# Whether a reference to a `var x = []` before its first element is a use needing T

`docs/design/language/04.2-construction-contexts.md` makes `var out = [];`
a `T[>..]` whose `T` "is fixed by the first mutation that supplies an
element"; before it `.len` may be read and "any other use that needs `T` is
a compile error". It does not say whether binding a reference (`let r =
&t;`, or `t` as a reference argument) needs `T`, nor whether a push through
that reference fixes `T`.

`tests/coverage/tcb_pending_ref_format.honk` expects `var t = []; let r =
&t; r.push(7);` to fix `T` as `i64`. `honki` rejects a probe of those lines
at the `&t` ("the element type of this array is not known yet (it was
declared with `= []`): push or append into it first, or annotate the
declaration", `honki/check/pending.honk`, `pend_use`), which only `.len`,
`push` and `append` on the variable itself pass.

Options: (a) a reference to the array does not need `T`, and a mutation
through it fixes `T` (the case stands); (b) a reference needs `T`, so the
case's second part is a rejection.
