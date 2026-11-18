# honki accepts a fixed-mode ADT with a variable-size payload

`docs/design/language/03.5-algebraic-data-types.md` requires every
variant of a fixed-mode ADT to be fixed-size. `honki check` accepts

```honk
enum W { A { x: u8 }, B { s: varint } }
// let w: W = W.A { x: 1 };
```

and `honki/run/layout.honk` (`cimage`) then lays a `W[>..]` out as a
fixed-mode image holding varints in each payload's room. `honkc` rejects
at `let w`: "enum W has non-fixed-size payloads and can only be used in
variable mode (W..)".

Fix: reject a fixed-mode use (`x: W`, an element `W`) of an enum one of
whose variants is not fixed-size, in `honki/check/`.
