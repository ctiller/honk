# Evidence eligibility is missed inside refinement predicates

`docs/design/04-proofs-and-lean-kernel.md` prohibits runtime evidence on a
quantified obligation. This program is accepted and exits 0 on both main
and the change:

```honk
program main() / {} {
    let x: i64 where {
        let y: i64 where forall b: bool, it > 0 = 1 by runtime_check();
        true
    } = 1 by {};
}
```

The inner binding explicitly runtime-checks a quantified refinement.
`honki/check/scoped_obligations.honk` checks a binding's predicate for
quantifiers but does not walk the predicate's own local evidence scopes.
Traverse checked refinement predicates with their own evidence context and
reject the inner `runtime_check`.
