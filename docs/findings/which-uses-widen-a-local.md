# Which uses of an unannotated local widen its ADT shape?

`docs/design/language/04.4-assignability.md` (§4.4) infers one type for an
unannotated local "across its initializer, assignments, mutations, and
uses throughout the function", "selecting the narrowest ADT shape
(`Enum.Variant` < `Enum` < `Enum..`, §8.2)".
`docs/design/language/08-adts-in-use.md` (§8.2): a single variant "widens
to `Shape` ... when ... passed to a `Shape` ... consumer" and to `Shape..`
when "a `Shape..` consumer requires variable mode".

`tests/codegen/adt_adaptation.honk` expects one local to keep its
variant's type although it is given, by value and without `copy`, where
each goes:

```honk
let c = Shape.Circle { r: 1 };
var s: Shape = c;
let v: Shape.. = c;
let cs: Shape.Circle[2] = [c, circle(8)];
```

Were `c` a `Shape..`, each of these uses would be an error (§4.1, §8.2).

What a program prints can depend on it, where the consumer takes a
reference:

```honk
fn bump(s: Shape..&) { ... }      // writes the payload
let j = if k == 0 { Shape.Circle { r: 1 } } else { Shape.Dot {} };
let c = j;                        // a copy of a Shape, a reference to a Shape..
bump(j);
print(f"{c}");
```

honki copies. honkc rejects the program: it takes `j` to be a `Shape..`
once a `Shape..&` is made of it, and refuses each use of `j` that a
`Shape..` does not allow or gives another meaning.

Question: which uses of a local widen it?
