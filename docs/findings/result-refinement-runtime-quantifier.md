# Runtime evidence accepts a quantified result refinement

`docs/design/04-proofs-and-lean-kernel.md` §4.1 and
`docs/design/05.2-demands-through-honki.md` require a static rejection of
runtime-check evidence for any quantified obligation, including bounded ones.

```honk
fn f(n: i64) -> (i64 where forall b: bool, it > 0) {
    return n by runtime_check();
}
program main() / {} { f(0); }
```

The existing reference binary accepted this program and its run exited 0.
`honki/check/expr.honk` checks quantifiers of the returned expression, not
its destination refinement. `honki/run/refinement_evidence.honk` associates
runtime evidence with that refinement without checking eligibility.

Reject the evidence against the destination predicate during checking, for
direct and implicit returns as well as enclosing block evidence. Add a
rejection case and an unquantified valid neighbour. This gap does not depend
on the branch/break ownership question in
`docs/findings/result-refinement-evidence-through-control-flow.md`.
