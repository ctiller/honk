# `spec_and_proof_fn`'s `decreases`

`tests/proofs/spec_and_proof_fn.honk`'s `spec fn tri` declares
`decreases n` with no `requires` or `by`, so `n` may be negative where it
is entered and no proof discharges it (proofs §4.1, language §7.8).
