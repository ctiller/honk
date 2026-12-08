# `stmt_evidence_claims_ok` relies on an unproven overflow

`tests/proofs/stmt_evidence_claims_ok.honk` line 19, `s += i;`, has no
evidence, and the floor (`docs/design/04.2-proof-automation.md`) has no fact
bounding `s` in the loop (its only invariant is `0 <= i`), so its
`Check::overflow` obligation is unproven and `expect: "ok"` does not follow.
It is `tests/errors/stmt_evidence_redundant_semi.honk`'s counterpart.

Fix: bound `n` in `requires` and add an invariant bounding `s`.
