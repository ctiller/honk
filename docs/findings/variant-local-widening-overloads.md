# Which overload widens an unannotated variant local

```honk
fn f(x: Shape&) -> i64 { x = Shape.Square { s: 5 }; return 1; }
fn f(x: bool) -> i64 { return 2; }
var c = Shape.Circle { r: 1 };
f(c);
```

What the text says: `docs/design/language/08-adts-in-use.md` (§8.2) makes
variant types first-class and says a variant value converts to its ADT
"where the ADT is expected"; honki gives `c` its initializer's type,
`Shape.Circle`. To give `c` to `f(x: Shape&)` as a writable reference,
`c`'s storage must be a `Shape`. honki widens such a local to its enum
when every use of it takes the enum
(honki/tests/typing/variant_lent_uses_ok.honk). With an overload set, a
use takes the enum only if every overload of that name does, so here `c`
stays a `Shape.Circle` and the call reports "no matching overload".

Question: when the functions of a name differ at a local's position
(one takes a writable reference to the enum, another something else),
does a call of that name widen the local to its enum, and if so by
which overload: the one the call would pick, any that takes the enum,
or none?
