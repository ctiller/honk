# Proof by evaluation is beyond the automation floor

honkc (branch `proof-eval`, `honkc/proof/proof_eval.honk`) now decides a
closed `proof` claim by running it: no parameters, no quantifier left
once `use e;` witnesses replace `exists` binders, only calls of
executable functions. True within a step budget, with no unhandled
`Check`, is `proven`.

Spec text checked (`docs/design/04-proofs-and-lean-kernel.md`,
`docs/design/04.2-proof-automation.md`,
`docs/design/05.2-demands-through-honki.md`):

* proofs §4.1: "Executable `fn`s may be called in `proof` bodies and
  contracts with their `honki` semantics (targets §5.1) ... calls owe
  obligations to terminate without an unhandled `Check`"; "A `by` block
  proves `exists` with `use e;`, leaving `P` with `e` for the bound name".
* 04.2: honkc's automation "is outside the trusted base: its proofs are
  checked against `honki` (targets §5.2)". The floor every compiler must
  meet is "linear integer arithmetic ..., bit-vector decision
  (`bv_decide`), congruence closure, and propositional logic, from the
  facts in scope"; calls enter it only as "a called function's `ensures`"
  and "non-recursive helper call summaries". Running a call is not listed.
* targets §5.2: `honki` records "a `proof` declaration's claim" as an
  obligation, evaluable "on concrete values"; one "quantified over an
  unbounded domain is not evaluated".

So a machine-model evidence file
(`proof case_N() exists t: u64[], x64m::run(CODE, INIT, t, F) == OBSERVED
by { use [...]; };`) is `proven` under honkc only by automation beyond the
floor; a compiler with just the floor leaves it unverified, and rejects
a `verified(proven)` one. honk0 erases the proof
(tools §7.6).

Question: should the floor include closed-term evaluation? If so, the
spec would need: what "closed" is; the step budget (honkc: 2^28 loop
iterations and function entries, and 60 s), or that the claim's own fuel
argument bounds it; and that a `Check`, abort, or exhausted budget leaves
the claim unproven rather than refuted.
