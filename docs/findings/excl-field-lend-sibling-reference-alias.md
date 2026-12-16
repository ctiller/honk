# Which statement is rejected when a holder's plain reference names what its `excl` field lends?

```honk
struct P { x: i64[>..]&, y: excl i64[>..]& }
fn smash(r: excl i64[>..]&) { r.clear(); r.push(99); }
fn f(pp: excl P&, c: bool) {
    var z: i64[>..] = [0, 9];
    let r: excl i64[>..]& = if c { excl z } else { excl pp.y };
    let sx = pp.x[..];
    smash(excl r);
    print(f"{sx[0]}");
}
// main: a = [1, 2, 3], b = [4, 5]
var p = P { x: a, y: excl b };
p.x .= p.y;
f(excl p, false);
```

honki accepts this and prints 99: `sx[0]` was 4 when the slice was taken.
honkc rejects it at `smash`.

`tests/lifetimes/conditional_excl_lend_field_ok.honk` pins the body of `f`
(with `use2(excl r, pp.x)` for `smash`) as accepted, with `pp.x` a disjoint
sibling, so `f` cannot be where the program is rejected if the case stands.

Text for a rejection in `f`:
- an `excl` borrow with an inexact root, "or a container read", is "an excl
  use of every candidate local and caller parameter pointee of matching type"
  (`docs/design/language/05.1-grow-only-arrays.md`);
- a read out of a reference parameter is rooted inexactly
  (`docs/design/language/09.5-writability.md`, rule 3), and exactness is needed
  for "proving two references name distinct arrays"
  (`docs/design/language/09.2-roots-and-depth-check.md`);
- "Inside the function the target holds what it stores (§5.1 rule 4): a shrink
  of part of it conflicts with a reference it holds into that part and the
  function uses later" (`docs/design/language/09.6-borrow-rights.md`).

Text on the link: "A holder of `excl` may lend a lower right ...; that borrow
is live as any other, and `p`'s excl uses conflict with it while live" (same
file, Lending). It does not say whether storing that borrow beside the `excl`
field, or lending `p` `excl` afterwards, is the conflict.

Question (§9.6): is the program rejected inside `f`, which makes
`conditional_excl_lend_field_ok` a reject case, or in `main`, at the link
`p.x .= p.y` or at the lend `f(excl p, ...)`?
