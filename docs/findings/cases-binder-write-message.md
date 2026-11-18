# A case expects "cannot assign" where ten expect "cannot write through"

`tests/typing/const_argument_field_slice.honk` expects `cannot assign` at
14:42, the whole write `e = 6` through the binder of
`for &e in b.s` (`b: const Box&`). The same write through a read-only
by-reference binder or reference is expected as `cannot write through this
reference: non-writable provenance` in ten cases, among them
`tests/errors_tc/const_field_for_write.honk` (`for &c in t.counts { c = 0; }`)
and `tests/errors_tc/const_ref_element_for_write.honk`; `honk0` reports that
text there too. `honki` reports the error at 14:42 with that text.

Fix: `message: "cannot write through this reference"` in
`const_argument_field_slice.honk`, or say in
`docs/design/language/09.5-writability.md` which diagnostic a write through
a read-only binder gives.
