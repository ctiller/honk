# Whether from_bytes rejects a nested link whose pointee is not the element

`tests/errors_tc/serialize_field_pointee.honk` rejects `from_bytes<Deep[>..]>`
whose element holds `i64&<u16>?` ("has no verifier: ... not at an element of
the array"), but `docs/design/language/12-builtins-and-stdlib.md` makes only
plain or pool-relative references (and relative ones under `T[>..<]`) a
compile error; for self-relative ones it says they "must resolve to element
starts", a run-time validation failure. The case cites §6.2, §3.9, §3.10,
none of which states the rule.

The implementations differ where the link is nested: for `struct E { v: u8,
back: E&<u8>? }`, `struct R { k: u8, es: E[..2] }`, `honk0` and `honkc`
reject `from_bytes<R[>..]>`, while `honki` (`honki/check/serial.honk`
`rel_outside`, which descends `T[k]` and struct fields but not limited,
variable or ADT payload arrays) accepts it and returns `false` at run time.

Options: 1. state the compile error in §12 (pointee neither the element type
nor one of its variants, at any depth), and make `honki` descend every
nested array and payload; 2. drop the compile error: such an image is
rejected at run time, and the case becomes a run-time `false`.
