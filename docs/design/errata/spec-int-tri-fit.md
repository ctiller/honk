# `tri`'s return as `i64`

Proofs §4.6 makes `tri`'s `n + tri(n - 1)` an `int`, whose return as
`i64` must fit: `tests/proofs/spec_and_proof_fn.honk` now holds a false
obligation (n = 2^32). Fix: `tri` over `int` or `nat`, or a `requires`.
