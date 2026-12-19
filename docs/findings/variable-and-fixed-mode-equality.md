# Do an enum's two modes compare with `==`?

`docs/design/language/04.5-equality-and-comparison.md` (§4.5): "`==` and
`!=` are **structural** and require identical operand types (or compatible
array-family operands compared as slices)", and "**ADTs**: compared by tag,
then variant payload."

`Sh..` and `Sh` are the two modes of one enum (§3.5), with the same
variants, but different types; §4.5 names no exception for them as it
does for the array family.

```honk
enum Sh { Dot, Line { n: i64 } }
fn mkv(k: i64) -> Sh.. { ... }
let v: Sh.. = mkv(1);
let f: Sh = copy(v);
print(f"{v == f}");
```

honki prints `true`. honkc refuses the program: "== requires operands of
the same type, got Sh.. and Sh".

Question: may `==` and `!=` compare a value of an enum's variable mode
with one of its fixed mode (by tag, then payload), or are they different
types for §4.5, so that one side needs `copy` into the other's mode?
