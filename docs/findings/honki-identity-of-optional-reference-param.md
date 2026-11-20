# honki gives `p .== c` and `&p .== c` different answers for `p: T?&`

`docs/design/language/03.8-references.md` (§3.8): `.==` compares "the
addresses two references name"; "Taking `&` of a reference returns the
stored reference (references to references do not exist)".

With `fn same(p: Cell&?&, c: Cell&) -> bool { return p .== c; }` and
`fn same2(p: Cell&?&, c: Cell&) -> bool { return &p .== c; }`, given an
optional `o` bound to `cells[1]`, `same(o, cells[1])` prints `false`
and `same2(o, cells[1])` prints `true` (`identity_ref` in
`honki/check/elementwise.honk` takes `&` of an optional as the
reference it holds). Main's honki
rejects `same2` (".== needs references to the same type, got Cell?&
and Cell&").

The spec text does not say which address `p` names here:

* (a) the optional's slot in the caller: `p .== c` is `false`, and
  `&p` is then the reference the optional holds (`true`);
* (b) what the optional holds (no reference to a reference exists):
  both print `true`.

An ok case printing both comparisons is needed before honki changes.
