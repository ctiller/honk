# What is `copy` of an `if` or `match` whose branches are `&x`?

`docs/design/language/04.1-values-and-passing.md` (§4.1): "These
destinations give an `if`, `match`, `block`, `loop` or bare `{ }` no
explicit destination type annotation ...: ... an operand, or the value a
`for`, `[..]` or builtin works on. There, the construct copies a copyable
value from the selected branch ... A reference to a fixed-size value (`&x`
included) is copied as its pointee there". And: "`copy(x)`, which is a
fresh copy of the stored value".

`docs/design/language/09.2-roots-and-depth-check.md` (§9.2): "`copy(x)`,
... and `if`/`match`/`block`/`loop`/`{ }` expressions whose branches do not
join as a slice (§6.4) create a **temporary** when viewed in place".

```honk
struct S { a: i64, b: i64 }
var s = S { a: 4, b: 2 };
var s2 = S { a: 5, b: 2 };
let x = copy(if c { &s } else { &s2 });   // c true
s.a = 40;
print(f"{x}");
```

honki (70083076d) accepts it and prints `S { 40, 2 }`: its `copy` keeps a
reference to `s`. The same holds for `copy(match k { 0 => &s, _ => &s2 })`.
honkc refuses both: "copy of a temporary: the value is fresh already", as
it does `copy(if c { s } else { s2 })`.

Question: at `copy`'s operand, is an `if` or `match` whose branches are
each `&x` already a fresh copy of the selected pointee (§4.1), so that
`copy` of it is a copy of a temporary, or is it a reference that `copy`
copies the pointee of?
