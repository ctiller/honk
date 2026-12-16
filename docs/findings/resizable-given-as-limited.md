# A resizable array given where a `T[..k]` goes

```honk
fn take(s: u8[..16]) -> i64 { return s.len; }
var g: u8[>..] = [];
take(g);                 // or `let d: u8[..16] = g;`, a push, a field, `return g;`
```

* `docs/design/language/04.1-values-and-passing.md` (§4.1): "A variable- or
  resizable-class *lvalue* (a variable, field or element) binds by reference
  when its destination has a reference or slice type", and "At a value-typed
  destination [...] such an lvalue is an error unless it transfers a linear
  value under §9.8 (write `copy(v)` or `v[..]` explicitly)". `u8[..16]` is a
  value type, so by this each of these is an error.
* `tests/codegen/limited_array_adaptation.honk` expects `take(g)` and
  `let p: u8[..16] = pick(g);` (`pick` returning `u8[>..]&`) to be accepted,
  beside `take(g[..])` and `copy(g)`, citing §4.2, which does not mention it.

honkc accepts every such place, a function's final expression included. honki
accepts all but that one (`fn f(g: i64[>..]&) -> i64[..4] { g }` is rejected,
where `return g;` is accepted). In both, each such value has its elements
copied into the `T[..k]`'s own storage.

Question: is a variable or resizable array lvalue converted to a `T[..k]`
implicitly, its elements copied, or is it the error §4.1 describes? In the
first case §4.1 needs the exception and honki's final-expression case is a
bug; in the second the test changes to `copy(g)` or `g[..]`.
