# Does `copy` of an `if` whose branches are `&xs` copy a non-fixed `xs`?

`docs/design/language/04.1-values-and-passing.md` (§4.1): "A reference to
a fixed-size value (`&x` included) is copied as its pointee there". It
names no rule for a reference to a value that is not fixed-size.
`docs/design/language/03.8-references.md` (§3.8): "`copy(r)` explicitly
copies a copyable pointee".

```honk
var xs: i64[>..] = [1, 2, 3];
var ys: i64[>..] = [4, 5];
let c = xs.len == 3;
var y = copy(if c { &xs } else { &ys });
xs[0] = 9;
print(f"{xs} {y}");
```

honki (honki-copy-of-reference-branch, 2831c4b20) accepts it and prints
`[9, 2, 3] [1, 2, 3]`: it copies the array. honkc refuses it: "xs is not
fixed-size and is not copied implicitly (§4.1): pass copy(xs) for a
copy, or bind it by reference".

Both honki and honkc also refuse `fn pick(c: bool, x: S&, y: S&) -> S {
return copy(if c { &x } else { &y }); }` (S a fixed-size struct) as "copy
of a temporary: the value is fresh already", while both accept the same
operand at an untyped `let`.

No test under `tests/` copies a conditional whose branches reference a
value that is not fixed-size.

Question: when the branches of a conditional at `copy`'s operand are
`&xs` for an `xs` that is not fixed-size, does `copy` copy the selected
pointee, or is the conditional an error?
