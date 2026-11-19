# A store on a branch that returns still reaches a later return

Case: none. Both implementations reject this program, which no path makes
return a reference into `b`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn other(c: bool) -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    if c { x.link .= b; return N { v: 0.0, link: null }; }
    return x;
}
```

`docs/design/language/09.2-roots-and-depth-check.md` (Return): a returned
reference's root "must be visible to the caller ... on every return path";
(Merged values): "values from multiple paths (`if`/`match` branches, ...)
take the union". The then branch never falls through to `return x`, so no
path to that return stores `b` into `x`. `tests/lifetimes/funval_store_other_branch.honk`
covers the `if .. { store } else { return x; }` form only, which both
implementations now accept: an if's else branch and a later match arm start
from what the variables held at the branch's entry.

What each implementation does: `honk0 check` and `honkc check` report
"returning a reference rooted in b, which dies with this function (§9.2)"
at `return x`. After an if, a variable holds what either branch stored,
including a branch that cannot reach the join; dropping that branch's
stores is only sound if a `break`/`continue` (or a caught error) leaving
it also carries them to where it lands.

Options: (a) accept, as the "every return path" text reads: a branch that
cannot fall through contributes no stores to the join, and a jump out of
it carries its stores to its target; (b) keep the rejection and say the
check is per variable, not per path, after an if. A case for the chosen
reading.
