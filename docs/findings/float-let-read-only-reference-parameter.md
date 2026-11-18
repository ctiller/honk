# Whether a read-only `T&` instance of an adapting float let is a writable reference

`docs/design/language/06.3-conversions.md` makes a writable reference to an
unannotated float `let` an error; `docs/design/language/09.5-writability.md`
has a `T&` parameter specialize to the caller's constness, read-only where
the callee only reads. `tests/typing/float_literal_lets.honk` lets
`twice(d)` (`fn twice(x: f64&) -> f64 { x * 2 }`) take one "where no use
relies on its value". With `fn peek(r: f64&) -> f64 { r }`,
`let k = 0.5; print(f"{peek(k)}"); print(f"{half(k)}");` (`half` taking
`f32`) is rejected by `honki` ("k is bound to a writable reference here",
`honki/check/nonneg.honk` `judge_float_refs`) and runs on honk0 and honkc
(`0.5`, `0.25`).

Options: (a) any `T&` binding of such a let with a literal use is an
error; (b) only an instance that writes through it is. A case for peek.
