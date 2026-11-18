# honki roots a copy by declaration or plain assignment only

`honki/check/stmt.honk` and `honki/check/rebind.honk` give a view-holding
copy what each storage it may be read out of holds (`add_value_roots`,
`honki/check/destroot.honk`) for a one-name declaration and an assignment
from a place or call only. Language §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`) rejects each program
below at `a.clear()`, as honk0 does; honki accepts and runs them, printing
the reused storage (`ZZZ`):

* `tests/errors_tc/store_source_merged_slice.honk` with `var bx = bs[0];`
  replaced by `var bx = copy(bs[0]);`;
* the same with `var bx = Box { s: other[..] }; for x in bs { bx = x; }`;
* `tests/errors_tc/store_source_call_result.honk` with `fn two(p: Box[:])
  -> Box, i64 { return p[0], 1; }` and `var bx, n = two(hb.bs);` in place of
  `bx`'s declaration and `bx.s = first(hb.bs);`.

Fix: root `copy`'s result, a `for` element binding and each name of a
multi-name declaration as the copy they are; add the three under
`tests/errors_tc/`.
