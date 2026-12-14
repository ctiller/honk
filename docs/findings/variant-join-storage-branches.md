# Branches naming non-fixed variants, or references to variants

`docs/design/language/04.1-values-and-passing.md` (§4.1), on an
unannotated `let`: "A reference to a fixed-size value (`&x` included) is
copied as its pointee there", "`let r = if c { &a } else { &b };` makes
`r` a copy of `a` or `b`", and "A non-linear value still requires
explicit copying".

Variables of a variant with a resizable payload (`R.A { xs: i64[>..] }`):

```honk
let x = if k % 2 == 0 { a } else { b };    // a: R.A, b: R.B
let y = if k == 0 { a } else { a2 };       // a, a2: R.A
```

honki accepts the first (two variants) and rejects the second (one
variant) with "a is not fixed-size and is not copied implicitly (§4.1)".
honkc rejects both with that error.

References to different variants:

```honk
let x = if k == 0 { &l } else { &b };      // l: Sh.Line, b: Sh.Box
```

honki rejects: "branches have mismatched types: Sh.Line& vs Sh.Box&".
honkc copies each pointee, joins the copies to `Sh`, warns that the `&`s
are redundant, and runs it.

Questions: must `a` be copied explicitly when the other branch is another
variant, as when it is the same one? Do `&l` and `&b` of different
variants join as copies of their pointees to the enum?
