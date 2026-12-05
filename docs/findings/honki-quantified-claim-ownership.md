# Quantifier eligibility crosses an inner claim's evidence boundary

`docs/design/04.8-evidence-scope.md` assigns evidence to individual claims
and makes an explicit inner proof mask surrounding evidence. The reference
rejects this program at the outer `runtime_check`:

```honk
program main() / {} {
    {
        assert {
            assert forall b: bool, b == b by {};
            true
        };
    } by runtime_check()
}
```

The observed diagnostic is `runtime_check cannot discharge an assert with
a quantifier`. The quantified assertion has its own proof; the surrounding
assertion's result is `true`. Moving the inner assertion into a separate
explicitly proved block before `assert true` is accepted.

`honki/check/evidence_scope.honk` asks `quant_kind` about the entire outer
predicate. `honki/check/quants.honk` includes nested assertions regardless
of their evidence. Separate a claim's quantifiers from obligations incurred
while computing it, retaining each nested claim's own eligibility check.
