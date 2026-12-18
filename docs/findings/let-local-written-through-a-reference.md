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
contents remain mutable unless the type is `const T` (`let xs = [1, 2,
3]; xs[0] = 9;` is valid ...)". `docs/design/language/09.5-writability.md`
(§9.5) lists the read-only origins of a view, among them "constant
globals (`let`/`const`, §11.1)" but not a `let` local, and says "All
other `&x` ... are writable". A parameter written `T&` takes the
caller's constness (§9.5, §9.7).

So `&c` is writable, and `sq` may assign `x` whole. For a scalar, or any
value assigned whole through the reference, that replaces all of `c`,
which `c = 5` would do and §4.4 forbids for a `let`. honki accepts it
and prints 5. With `c` a `const` parameter or a `let` global, honki
rejects both forms, `sq(id(c))` included.

Question: does a view of a `let` local grant write, so that a callee may
assign the whole variable through it, or is assigning a `let` local
whole through a reference the reassignment §4.4 forbids (and if so, is
`&c` read-only, or only its whole assignment an error)?
