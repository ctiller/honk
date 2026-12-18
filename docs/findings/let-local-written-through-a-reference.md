# A `let` local written whole through a reference

```honk
fn sq(x: i64&) { x = 5; }
fn id(x: i64&) -> i64& { return x; }
let c: i64 = 1;
sq(c);       // or sq(id(c))
print(f"{c}");
```

What the text says: `docs/design/language/04.4-assignability.md` (§4.4):
"`let` prevents whole-variable or whole-field reassignment. A local's
contents remain mutable unless the type is `const T` or the local is used
as a compile-time named constant". `docs/design/language/03.1-scalars.md`
(§3.1): "A **named constant** is any `let` (global, or local whose
contents are not mutated in the function body)" with a compile-time
initializer. `docs/design/language/09.5-writability.md` (§9.5) lists the
read-only origins of a view, among them "constant globals (`let`, §11.1)"
but not a `let` local, and says "all other `&x`, `x[..]`, and non-`const`
slot loads" preserve writability. A parameter written `T&` takes the
caller's constness (§9.5, §9.7).

`c` is mutated only in `sq`'s body, not in `main`'s, so by §3.1's words it
may be a named constant, whose contents §4.4 makes immutable; or `&c` is
writable and `sq` may assign `x` whole, which for a scalar replaces all of
`c`, as `c = 5` would. honki takes the second reading and prints 5. With
`c` a `const` parameter or a `let` global, honki rejects both forms,
`sq(id(c))` included.

Question: may a callee assign a `let` local whole through a reference to
it (`sq(c)` above), or is that a mutation that makes `c` no named
constant, or a reassignment §4.4 forbids, and so a compile error?
