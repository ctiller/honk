# An annotated fixed-mode local passed to a `Sh..&` parameter

`docs/design/language/03.5-algebraic-data-types.md` (§3.5) has the two
modes of an ADT "chosen at the declaration site", and forbids interior
references into a fixed-mode payload.
`docs/design/language/08-adts-in-use.md` (§8.2) widens only an
unannotated local to `Shape..` for a `Shape..` consumer.

```honk
enum Sh { Dot, Line { n: i64 } }
fn vsr(s: Sh..&) -> i64 { return match s { Dot => 1, Line & l => l.n }; }
let a: Sh = Sh.Line { n: 4 };
print(f"{vsr(a)}");
```

honki accepts this and prints `4`, as it does for an element of a
fixed-mode array. honkc rejects it: "cannot pass Sh as Sh..&".

Question: may storage written as fixed-mode `Sh` be passed to a `Sh..&`
parameter?
