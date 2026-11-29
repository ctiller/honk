# Evidence for checks that no expression holds

Proofs §4.1 (`docs/design/04-proofs-and-lean-kernel.md`) makes every `Check` an obligation that, unproven by
automation, needs `by { ... }`, and gives the forms `e by { ... }`,
`assert P by { ... };`, contract `by`s, a function's trailing `by`, and
block proofs (`{ ... } by { ... }`). Language §9.3 and §14.1
(`docs/design/language/09.3-runtime-checks.md`,
`docs/design/language/14.1-statements-and-expressions.md`) leave three
kinds of check without an expression of their own:

1. **Assignment statements.** `x += y`, `x++`, `x--` and a whole
   assignment to a limited array are statements (`assign`, `incdec`), so
   no `e by` holds them.
2. **Places.** Whether `(a[i] by { ... })` is still a place (an assignment
   target, under `&`, a mutating method's receiver) is not said.
3. **Interpolations.** §2.2's brace matching inside `f"{(a[i] by { ... })}"`
   (the by-block's own `{ }`) is not stated.

honkc (`honkc fix-evidence`, the evidence rule in
`honkc/driver/fix_evidence_rule.honk`) judges these sites by the `by`
around them: the function's trailing `by`, or else a block proof around
the statement (`{ xs[i] += v; } by { runtime_check(); }`) or `e by` around
the enclosing value, so none is exempt. honkc today rejects
`f"{a[i]}" by { ... }` ("unknown function: str"), so the tool wraps the
enclosing statement instead.

Questions: is a block proof around one statement the intended form for an
assignment's or a written place's checks (§4.1 names block proofs only for
deferring invariant checks), or should assignments take a trailing `by`
(`x += y by { ... };`)? Is a proof expression a place? Do interpolations
nest braces?
