# A variable-mode variant's bare pad is undecided

`docs/design/language/03.2-structs.md` says bare `pad` "inserts nothing" in
variable-class layouts. A variable-mode ADT is variable-class
(`docs/design/language/03.5-algebraic-data-types.md`), but its variant's
payload may itself be fixed-size. With

```honk
enum K { A { x: u8, pad, y: u32 }, B }
// var kv: K..[>..] = []; push K.A { x: 3, y: 70000 }, then K.B
```

`honki run` gives `to_bytes(kv)` as `7 0 3 112 17 1 0 1` (the pad inserts
nothing); `honk0` and `honkc` give a 9-byte prefix over the same seven
bytes and two more.

Options: a variable-mode variant's payload is a variable-class layout
(bare pad inserts nothing), or it is laid out as the variant's own value
is (bare pad aligns, as in fixed mode, `tests/storage/variant_pad_images.honk`).
