# ADT storage of one mode lent as a read-only reference of the other

```honk
enum Sh { Dot, Line { n: i64 } }
fn rdv(s: const Sh..&) -> i64 { return 1; }
fn rdf(s: const Sh&) -> i64 { return 2; }
let s: Sh = Sh.Line { n: 3 };
let j: Sh.. = Sh.Line { n: 3 };
print(f"{rdv(s)} {rdf(j)}");
```

honki accepts both calls, a fixed-mode `Sh` lent as `const Sh..&` and a
variable-mode `Sh..` lent as `const Sh&`, and prints `1 2`.
`honki/tests/overloads/adt_reference_rank_ok.honk` relies on the first.
honkc rejects both ("cannot pass Sh as const Sh..&", "cannot pass Sh..& as
const Sh&").

What the text says:

* `docs/design/language/03.5-algebraic-data-types.md` (§3.5) gives the modes
  different layouts: fixed mode is "tag plus max variant payload", variable
  mode "tag plus actual variant payload".
* `docs/design/language/07.1-declarations-and-generics.md` (§7.1): "An
  argument matches exactly a parameter of its type, or of its type with
  rights dropped"; the coercions rule 3 lists are array-to-slice, literal
  fitting and implicit widening.

Neither says whether storage of one mode may be lent where a reference to the
other is wanted, even read-only.

Question: may `Sh` storage be lent as `const Sh..&`, and `Sh..` storage as
`const Sh&`?
