# honki rejects a float literal returned from a generic function of f32

`docs/design/language/07.9-return-from.md` checks `E` "against `R` as a
returned value is (literals adapt, §3.1)", and §6.3 lets a float literal
adapt to `f32`. With

```honk
fn h<T>(x: T) -> f32 { fn leave() { return 1.0000000596046448 from h; } leave(); return 0.0; }
```

`print(f"{h(1)}")` is rejected by `honki` at the call `leave()` ("expected
a value of type f32, got f64", the call-path check of
`honki/check/extent.honk`);
`honkc` prints `1.0000001`. The same literal returned `from` a non-generic `h`, or by a
plain `return` in a generic one, prints `1.0000001` under `honki`.

Fix: judge a literal `return ... from` value against each reached
specialization's result as a returned literal is (rounding once from
its text, §6.3), not as an `f64` converted.
