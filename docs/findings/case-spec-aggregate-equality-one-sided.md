# spec_exact_aggregates_and_constants shows only equal aggregates

`tests/proofs/spec_exact_aggregates_and_constants.honk` says arrays and
structs of exact values "compare memberwise by value … past any machine
width too", but `same_big`, `same_real` and `same_box` each compare two
identically computed values and claim `==` holds. An `==` that is always
true, or that compares only the low 64 bits, passes every claim.

Fix: add a claim that values differing only above bit 64 compare unequal,
such as `!(p == q)` with `p: int[2] = [(1 << 70) * k, 2]` and
`q: int[2] = [(1 << 71) * k, 2]`, which honki holds.
