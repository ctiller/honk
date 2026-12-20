# Whether a by-value ADT consumer widens an unannotated local

`tests/codegen/adt_adaptation.honk`:

```honk
let c = Shape.Circle { r: 1 };
var s: Shape = c;
print(f"{show(c)}");                       // fn show(s: Shape) -> i64
let cs: Shape.Circle[2] = [c, circle(8)];
```

The test expects this to run: `c` passed by value to a `Shape` parameter, and
assigned to a `Shape` variable, is still a `Shape.Circle` where the array
needs one. honki and honkc both accept it.

`docs/design/language/08-adts-in-use.md` (§8.2): type unification "selects
the minimum shape required by an expression's or variable's initializers,
branches, elements, and downstream uses", and a variant "widens to `Shape` /
`K[2]` when mixed with other fixed-size variants or passed to a `Shape` / `K`
consumer". By that, `show(c)` makes `c` a `Shape`, and `[c, circle(8)]` is
not a `Shape.Circle[2]`.

Question: does passing an unannotated local by value to an ADT consumer (a
parameter, or a variable's initializer) widen the local for its other uses,
or does the value convert there and the local keep its variant's type?
