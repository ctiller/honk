# An array literal of different fixed-size variants of one enum

`docs/design/language/08-adts-in-use.md` (§8.2): the minimum shape "widens
to `Shape` / `K[2]` when mixed with other fixed-size variants".
`docs/design/language/04.2-construction-contexts.md` (§4.2): "mixed
variants widen to the minimum common ADT mode (`K` / `Shape` for
fixed-size variants ...)".

```honk
fn line(n: i64) -> Sh.Line { ... }
let f = [line(k), Sh.Box { w: 1, h: 2 }, if k == 0 { line(9) } else { Sh.Dot {} }];
print(f"f {f[0]} {f[1]} {f[2]}");
```

honki types `f` as `Sh[3]` and prints `f Line { 0 } Box { 1, 2 } Line { 9 }`.
honkc rejects it: "expected a value of type Sh.Line, got Sh.Box". It takes
the first element's type, `Sh.Line` from the call, as the element type
and checks the others against it; an array whose elements are all variant
literals of one enum it does widen to the enum.

Question: does an array literal mixing a call of one variant with
literals or joins of other variants of the same enum widen to the enum,
as §4.2 and §8.2 say for mixed variants, or must its elements agree with
the first one's type?
