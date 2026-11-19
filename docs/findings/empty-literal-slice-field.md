# Whether `[]` stored in a const slice field outlives its statement

Two reject cases build a holder whose `const T[:]` field is given an empty
array literal, and expect the error at a later shrink:

* `tests/errors_tc/holder_param_forwarded_readback.honk` line 19:
  `var w = Walk { start: [], path: [] };` with
  `struct Walk { start: const Pos[:], path: Pos[>..] }`;
* `tests/errors_tc/trailing_block_sibling_view_shrink.honk` line 13: the
  field default `struct S { v: const i64[:] = [], items: i64[>..] = [] }`,
  used by `var s = S {};`.

Both read `[]` there as storage the variable may keep. The spec reads it as
a temporary:

* §4.2 (`docs/design/language/04.2-construction-contexts.md`), Viewing: "a
  `T[k]` or `T[]` literal may act as a read-only temporary in any read-only
  expression context ... lasting to the end of its statement".
  `tests/typing/empty_array_slice_args.honk` relies on this for `[]` at a
  slice parameter ("a temporary array of the parameter's elements that the
  slice views whole (§4.2)").
* §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`), Temporaries:
  "Array, struct, and variant literals ... create a temporary when viewed in
  place", and "References or slices into a temporary may be passed down to
  callees or bound within inner scopes (`let s = f()[..];` is an error ...)".
* Only string literals are static data (§1, §3.7); §9.5's read-back
  candidates mention "static data for literal-capable types" without saying
  which literals are.

No text makes an empty literal static data or gives a slice slot an empty
value without a temporary. (`default<T>()` gives "empty for slices", but
the cases write `[]`.)

What each implementation does: honk0 and honkc reject both cases at the
literal ("storing a reference rooted at <temporary>, which does not outlive
the destination (§9.2)", 19:27 and 13:30), as they do for
`let s: const i64[:] = [];` and `w.s = [];`.

Past the literal (with `start: p0[..]` for a local `p0`, and `v: e[..]`),
honk0 and honkc still differ from the oracles: the first case is rejected at
the call `mid(excl w)` (line 22, "cannot call mid: it shrinks w while w is
still used") rather than in `step` at line 16; the second is rejected at
line 19 as expected but names the lent field's holder ("it shrinks s while s
is still used"), not `s.items`.

Options: an empty array literal at a `const` slice destination is static
data (an empty view of no storage, like `""` for `u8`), so it may be
stored anywhere; or it is a temporary as §4.2 says, and the two cases write
a static or variable-rooted view instead of `[]`.
