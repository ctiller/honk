# honki: an array of one payload-carrying variant loses the variant

`docs/design/language/04.2-construction-contexts.md` (§4.2): "elements
of a single payload-carrying variant
(`[Shape.Circle { r: 1.0 }, Shape.Circle { r: 2.0 }]`) select the variant
element type (`Shape.Circle[2]`) unless mixed with another variant or used
where the parent ADT (`Shape` or `Shape..`) is required".
`docs/design/language/08-adts-in-use.md` (§8.2) says the same:
such an array "stays `Shape.Circle[2]`" when only used as that variant.

```honk
enum Sh { Dot, Line { n: i64 }, Box { w: i64, h: i64 } }
fn line(n: i64) -> Sh.Line { ... }
let f = [Sh.Line { n: 5 }, Sh.Line { n: 6 }];
let b = [line(3), Sh.Line { n: 4 }];
print(f"{f[0].n} {b[0].n}");
```

honki types both arrays as `Sh[2]` and rejects each field read: "no field
access on a value of type Sh". honkc does the same for `f`, the
all-literal form of §8.2's example, but types `b`, which has a call among
its elements, `Sh.Line[2]` and reads `b[0].n`
(`honkc/tc/testdata/variant_branches/arrays_as_base.honk`). So honkc
follows the text only when an element is a call.

Question: is the typing of these arrays as `Sh[2]` (honki for both, honkc
for the all-literal one) a bug against §4.2 and §8.2, or does the text
mean something else here?
