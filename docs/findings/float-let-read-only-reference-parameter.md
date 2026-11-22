# honki rejects read-only `f64&` parameter with adapting float `let`

Language §6.3 (`docs/design/language/06.3-conversions.md`) specifies that a
reference to an unannotated adaptable float `let` is read-only (`const f64&`):
passing it to a read-only `f64&` parameter (`fn peek(r: f64&) -> f64 { r }`)
is valid, while writing through it or binding it to a writable slot is a
compile error unconditionally.

With `let k = 0.5; print(f"{peek(k)}"); print(f"{half(k)}");` (`half` taking
`f32`), `honk0` and `honkc` accept and print `0.5` and `0.25`, but `honki`
rejects (`honki/check/nonneg.honk`, `judge_float_refs`). Fix `honki` to allow
read-only `f64&` calls and reject writable ones unconditionally, and add a
case for `peek(k)`.
