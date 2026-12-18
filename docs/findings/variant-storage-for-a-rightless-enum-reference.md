# A variant's storage given for an enum reference written without a right

```honk
fn read(l: L&) -> i64 { match l { A a => 1, B b => 2, C c => 3 } }
fn sq(x: Shape&) { x = Shape.Square { s: 5 }; }
var v: L.B = L.B { ... };
var c: Shape.Circle = Shape.Circle { r: 1 };
read(v);   // honki/tests/typing/variant_field_results.honk
sq(c);     // would leave a Square in a Circle's storage
```

What the text says:
`docs/design/language/09.7-inferred-and-declared-rights.md` (§9.7) makes a
parameter written `T&` take "the caller's right capped at append", and
"The body's uses are checked against that right".
`docs/design/language/08-adts-in-use.md` (§8.2) makes variant types
"first-class types, usable directly and behind references
(`Shape.Circle&`)", and a variant "widens to `Shape` / `K[2]` when mixed
with other fixed-size variants or passed to a `Shape` / `K` consumer".
Neither says what right a variant's storage grants when given for a
reference to its enum: write, as its own declaration (`var`) grants, or
read only, as storage of the enum's type would need.

honki/tests/typing/variant_field_conversions.honk (`fn read(l: L&) -> L
{ return l; }`) and variant_field_results.honk (the `match` above) give a
variant's storage for `L&` and expect it accepted. Writing a different
variant through that reference would break the storage's type. honki
accepts a callee that only reads the parameter and rejects one that may
write it, or may pass it on where it could be written (a returned
reference, a store, a capability member, a function value). That reading
is forced by soundness plus those two tests, not by text.

Question: what may a variant's storage given for an enum reference
written without a right do in the callee: is the right it carries read
only (as the enum's storage would need), write (as its declaration
grants), or something the text should state another way?
