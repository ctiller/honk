# Does converting a value to its own type raise its fields' refinements?

`docs/design/04.8-evidence-scope.md` gives expression evidence the
obligations of converting the value where it goes. It does not say
whether converting a value to the type it already has raises the
refinements on that type's fields or elements.

```honk
struct S { f: (i64 where it > 0) }
fn take(s: S) -> i64 { s.f }
fn id(s: S) -> S { s⚠️ }
let k = take(s⚠️);   // s: S
let t: S = s⚠️;
```

- `honki`, `honkc` and `honk0` accept each mark above, counting the
  field's refinement as an obligation.
- They reject the mark when `take` takes `S&`: a reference parameter
  binds a place (language §7.2) and converts nothing.
- A top-level refinement, `pos(x⚠️)` with `x` and the parameter both
  `(i64 where it > 0)`, is accepted too.

Options:

1. The source type does not matter: converting to a type with a refined
   field raises its refinement, so every mark above covers it (what the
   three do).
2. A value already of the destination type raises nothing: every mark
   above covers nothing and is an error.
