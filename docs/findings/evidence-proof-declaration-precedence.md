# Proof declaration evidence versus an enclosing block proof

`docs/design/04.8-evidence-scope.md` gives each obligation to the innermost
applicable explicit `by`, forbids outer evidence from rescuing an empty
inner proof, and retains the declaration-evidence rule in
`docs/design/04-proofs-and-lean-kernel.md` §4.1: a call with no `by` of
its own in a `proof` declaration takes the declaration's evidence.

```honk
fn eligible(n: i64) -> bool { n >= 0 }
fn need(n: i64) requires eligible(n); {}
proof p(n: i64) requires n >= 0; {
    { need(n); } by {};
    true
} by { fuzz(); };
```

The call has no `by` of its own, but an explicit block proof encloses it.
The innermost-owner rule selects that empty proof; the retained declaration
rule selects `fuzz`. The text does not say whether declaration evidence is
a fallback after enclosing expression/block evidence, or an exception
that overrides it. This is a logical ownership conflict, not an observed
compiler result.

Specify precedence in both sections: either declaration evidence applies
only without intervening applicable evidence, or calls in declarations
explicitly bypass enclosing expression/block evidence. Retain a case for
an inner empty proof and a different declaration tier.
