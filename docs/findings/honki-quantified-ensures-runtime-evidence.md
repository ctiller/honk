# Quantified postconditions accept runtime evidence

`docs/design/04-proofs-and-lean-kernel.md` forbids `runtime_check()` on a
quantified obligation, bounded or not. The reference checker accepts:

```honk
fn f() ensures forall b: bool, b == b; {} by runtime_check()
program main() / {} { f(); }
```

`honki/check/scoped_obligations.honk` checks function evidence but never
checks the quantifier eligibility of the `ensures` it discharges.
`honki/run/call.honk` uses that evidence for postconditions.

Check the declared or inherited postconditions for forbidden quantifiers
when function evidence calls the builtin `runtime_check`, and add a
rejection case with a decidable neighbour. The inspected main code also
lacks this eligibility check; this defect predates the scope change.
