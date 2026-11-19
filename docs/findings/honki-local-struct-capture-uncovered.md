# Block-local struct verdicts on enclosing type parameters that no case pins

`honki/check/localtypes.honk` keeps a block-local struct whose field types
name an enclosing function's type parameter as generic over those
parameters too, each bound as the enclosing instance binds it
(`docs/design/language/03.2-structs.md`). Only
`tests/typing/local_type_enclosing_generic.honk` (`struct Box { v: T }` in
`wrap_val<T>`, printing 99) pins it. Each of these, rejected before with
"unknown type: T", needs a case:

* ok: `fn f<T>(x: T) -> i64 { struct Box { v: T, n: i64 } let b: Box =
  Box { v: x, n: 7 }; let c: Box = b; return c.n; }` (`f(1)`, `f(true)`
  print 7); `struct Box { v: T[>..] }` built `Box { v: [] }` and pushed
  `x`; `Box { v: 5 }` in `f<i32>`'s instance (the literal at `i32`); a
  nested `fn g(b: Box) -> T` and a nested `fn g<U>` using `Box`;
* ok: generic `struct P<U> { a: U, b: T }`, as `P<i64> { a: 4, b: x }`
  and as `P { a: 4, b: x }` given to `let q: P<i64>`;
* reject: `let b = Box { v: true };` in `f<i64>`'s instance, "expected a
  value of type i64, got bool"; `P<bool> { a: 4, b: x }` at `4`;
* not defined: `Box<T> { v: x }` ("type arguments to this type", as for a
  non-generic struct); `struct Out { i: In }` beside `struct In { v: T }`
  (the binding of `T` is not in force at `Out`'s fields); and a function
  whose result holds such a struct, `fn make<T, U>(x: T, ignored: U) {
  struct Box { value: T } Box { value: x } }`: whether `make(1, true)` and `make(2, 3)` give one type is the
  open question of `docs/findings/local-type-instantiation-identity.md`.
