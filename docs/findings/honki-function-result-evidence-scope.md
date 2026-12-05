# Function evidence still checks return refinements in the reference

`docs/design/04.8-evidence-scope.md` excludes return-value refinements from
a function's trailing evidence. `honki/run/call.honk` instead computes
`rt` from `fd.by` and uses it when a result refinement is false, choosing
`Check::contract` instead of a hole.

The conflicting input is:

```honk
fn narrow(n: i64) -> (i64 where it > 3) { n } by runtime_check()
program main() / {} { narrow(2); }
```

This is a source-level contradiction: the reference build attempted during
review exited 1 without producing a binary, so no reference execution is
claimed. The prior prose allowed this reference behavior; the ensures-only
rule makes it inconsistent. `docs/design/05-reference-semantics.md` makes
the reference code specification, not compiler implementation lag.

Fix: derive return-refinement evidence from its applicable local scope,
independently of the function's postcondition evidence, and cover both forms
with reference outcomes and false-obligation witnesses.
