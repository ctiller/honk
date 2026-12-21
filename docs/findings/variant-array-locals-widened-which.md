# Which variant-array locals widen when either one would do

```honk
enum Z { B { p: i64, q: i64 }, T { x: u8 }, D }
fn h(x: Z[:], y: Z.T[:]) -> i64 { return 1; }
fn h(x: Z.T[:], y: Z[:]) -> i64 { return 2; }
fn h(x: Z[:], y: Z[:]) -> i64 { return 3; }   // (o3 only; o1 lacks it)
program main() -> i64 / { Stdio, Foreign } {
    let a = [Z.T { x: 2 }, Z.T { x: 5 }];
    let b = [Z.T { x: 3 }, Z.T { x: 4 }];
    print(f"{h(a, b)}");
    return 0;
}
```

What the text says: `docs/design/language/04.2-construction-contexts.md`
(§4.2): "elements of a single payload-carrying variant
(`[Shape.Circle { r: 1.0 }, Shape.Circle { r: 2.0 }]`) select the variant
element type (`Shape.Circle[2]`) unless mixed with another variant or used
where the parent ADT (`Shape` or `Shape..`) is required".
`docs/design/language/04.4-assignability.md` (§4.4) infers an unannotated
local's type "across their initializer, assignments, mutations, and uses
throughout the function", "selecting the narrowest ADT shape".

Each of `a` and `b` is "required" to be a `Z[2]` only if the other is not.
In o1 (the first two overloads), `a` at `Z` picks the first (1), `b` at `Z`
the second (2); both at `Z` match neither, and neither at `Z` matches
neither. In o3, `a` alone gives 1, `b` alone 2, both 3. The narrowest
shape is then one of two minimal sets, which the text does not order;
declaration order would pick one.

Main's honki types such literals at their ADT's elements: it rejects o1 and
prints 3 for o3. honki-variant-array-literal keeps main's result wherever
more than one minimal set of locals at the ADT's elements makes the program
stand.

Question: when more than one minimal set of unannotated variant-array locals
at their ADT's elements makes a function's uses type-check (o1, o3), which
does §4.2 select: one of them (by what rule), every local at the ADT's
elements, or is the program rejected?
