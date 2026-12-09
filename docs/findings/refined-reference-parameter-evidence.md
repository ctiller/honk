# Is binding a refined reference parameter an obligation?

`docs/design/language/07.2-parameter-passing.md` binds a reference
parameter to the argument's place, and
`docs/design/language/03.8-references.md` gives references. Neither says
whether binding a place to a reference whose target type is refined
checks the refinement.

```honk
fn f(x: (i64 where it > 0)&) -> i64 { x }
let n = 0;
let k = f(n)⚠️;
```

- `honki`, `honkc` and `honk0` run `f(n)` without the mark and give 0,
  checking nothing.
- They reject the mark as covering nothing; main's `honki` ran it.

Options:

1. Binding converts nothing (as for an unrefined target): `f(n)` needs
   no evidence, and the mark is an error.
2. Binding checks the target's refinement: `f(n)` raises `n > 0`, the
   mark covers it (exit 70 here), and without it the call needs a proof.
