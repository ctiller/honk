# A place of a variant type lent as its enum's reference

```honk
enum N { B { y: i64 }, C { p: i64, q: i64 } }
fn setc(n: N&) { n = N.C { p: 1, q: 2 }; }
var v: N.B = N.B { y: 3 };
setc(v);
```

After the call `v`, declared `N.B`, would hold an `N.C`. The same holds of a
field or array element of type `N.B`.

The text does not say whether the call is valid:

* `docs/design/language/08-adts-in-use.md` (§8.2) calls variant types
  "first-class types, usable directly and behind references
  (`Shape.Circle&`)" and orders `Shape.Circle` < `Shape`. The widening it
  describes is of an expression's or variable's inferred type, not of a
  declared place behind a reference.
* `docs/design/language/07.2-parameter-passing.md` (§7.2) lends an argument
  to a reference parameter and says nothing of one of a narrower ADT shape.

honkc rejects it ("cannot pass N.B as N&"), for a `const N&` parameter too.
honki accepts both. It then leaves `v` holding an `N.C`, or, where the enum's
payloads hold its own variant types (`honki/check/nest.honk`), so that an
`N.B` has fewer cells than an `N`, ends the run with "honki does not define
this yet" at the assignment.

Question: may a place declared with a variant type be lent as `N&`, and as
`const N&`?

## An unannotated local

For `var v = N.B { y: 3 };` the text does say: §8.2 widens the variable's type
to the enum when it is "passed to a `Shape` / `K` consumer", and §4.4 infers
it from "initializer, assignments, mutations, and uses throughout the
function". So `setc(v)` is valid, and `v` is an `N`. honkc rejects it. honki
infers this only for an enum of `honki/check/nest.honk`, where the local is an
argument for a writable `N&` and every other use of it would take an `N` too
(`lent_shape`); else it treats the local as the declared `N.B` above. Both
reject `v = N.C { p: 1, q: 2 };`. Fix, in both: infer an unannotated local's
ADT shape from all its uses.
