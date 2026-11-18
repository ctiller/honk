# honki does not range-check a link into a nested limited array

`docs/design/language/03.9-relative-references.md` range-checks every
self-relative store within its storage root, with byte offsets from
`docs/design/language/13-c-representation.md` §13.2. `honki/run/layout.honk`
(`rel_check`) judges a link only when its target's storage is its field's,
but a limited array inside the root has storage of its own, so with

```honk
struct E { v: u8, link: E&<u8>? }
struct R { head: E&<u8>?, es: E[..200] }
// var r = R { head: null, es: [] }; 200 pushes into r.es
r.head .= r.es[63];   // byte 2 + 2*63 = 128 from head: past i8
```

`honki run` stores it with no `Check::convert` (a handler unwinding -6
prints `63`; `r.es[62]`, 126 bytes, fits). The same holds with `r` an
element of an `R[>..]`. `honk0` and `honkc` both raise `convert` (`-6`).
A fixed array (`E[100]`) in place of `es` is judged.

Fix: give a nested limited array's cells their byte offset in the
enclosing root (its holder's offset plus its length field's width), so
`root_byte` resolves the target and field to one root.
