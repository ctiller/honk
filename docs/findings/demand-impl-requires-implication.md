# Implementation `requires` implication obligation is not checked or covered

Proofs §4.4 (`docs/design/04.4-demands-and-evidence.md`) specifies that an
implementation `requires` not implied by the demand's is a compile error,
judged uniformly by the prover as a `proven` obligation (`demand requires =>
impl requires`, an omitted demand `requires` meaning `true`, admitted under
`--admit` and rejected if unproved or refuted).

`honki` (`honki/check/demands.honk`, `requires_match`) currently accepts only
identical syntax and reports other pairings as unsupported; `honk0` and
`honkc` reject any `requires` beside an absent demand `requires` at typecheck
(matching `tests/proofs/demand_impl_requires_reject.honk`'s current
`phase: "typecheck"`) while accepting any pairing when the demand has a
`requires` (e.g. `requires x > 0` vs `requires x > 5`). Implement the
implication obligation check, record its position in
`docs/design/05.2-demands-through-honki.md`, update
`tests/proofs/demand_impl_requires_reject.honk` to `phase: "proof"`, and add
cases for differing demand/implementation `requires`.
