# Which type `self` has in a variant literal is undecided

`docs/design/language/03.9-relative-references.md` permits `self` "inside
struct and variant literals" only where "the pointee matches the
constructed type". For `enum S { Nil, C { v: varint, me: X&<u16> } }` and
`xs.push(S.C { v: 300, me: self })` into `xs: S..[>..]`:

* `X = S..`: `honki` rejects ("self here is a value of type S.C"),
  `honk0` and `honkc` accept and print the image `10 1 216 4 253 255 ...`.
* `X = S.C`: `honki` accepts and runs it (same image), `honk0` and `honkc`
  reject ("self here is a value of type S..").

Options: the variant type (`S.C`), the variable-mode ADT (`S..`), or both.

`tests/storage/self_relative_adt_payloads.honk` (114:44) writes
`rs.push(R.Ring { v: 1, next: self })` with `next: R..&<u16>`, which
`honki` rejects the same way.
