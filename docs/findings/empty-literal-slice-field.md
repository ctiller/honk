# Whether `[]` stored in a const slice field outlives its statement

Two reject cases give a holder's `const T[:]` field an empty array literal
and expect the error at a later shrink:

* `tests/errors_tc/holder_param_forwarded_readback.honk` line 19:
  `var w = Walk { start: [], path: [] };` (`start: const Pos[:]`);
* `tests/errors_tc/trailing_block_sibling_view_shrink.honk` line 13: the
  field default `v: const i64[:] = []`, used by `var s = S {};`.

Spec checked:

* §4.2 (`docs/design/language/04.2-construction-contexts.md`), Viewing: a
  `T[k]` literal "may act as a read-only temporary in any read-only
  expression context ... lasting to the end of its statement";
  `tests/typing/empty_array_slice_args.honk` reads `[]` at a slice
  parameter that way.
* §9.2 Temporaries: literals "create a temporary when viewed in place", and
  views of one may not outlive the statement (`let s = f()[..];` is an
  error).
* Only string literals are static data (§1, §3.7).

No text makes `[]` static data or lets a slice slot keep it.

honk0 and honkc reject both at the literal: "storing a reference rooted at
<temporary>, which does not outlive the destination (§9.2)" (19:27, 13:30),
as for `let s: const i64[:] = [];`. With the literal replaced by a local's
view, the first is rejected at `mid(excl w)` (line 22, "it shrinks w while w
is still used"), not in `step` at line 16; the second at line 19 as
expected, but naming `s`, not `s.items`.

Options: `[]` at a `const` slice destination is static data (an empty view,
like `""`), storable anywhere; or it is a temporary as §4.2 says, and the
cases write a static or variable-rooted view instead.
