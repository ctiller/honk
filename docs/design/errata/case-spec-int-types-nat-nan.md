# spec_int_types_ok is false at nan

Proofs §4.6 and language §3.1 make `nan` a `nat`, so
`tests/proofs/spec_int_types_ok.honk`'s `proof tri_at_least(n: nat)
tri(n) >= n` is false at `n = nan` (orderings with nan are false) and
`tri`'s `decreases n` fails at entry; its ok oracle, and its role as
counterpart for spec_int_fit_reject and spec_int_nat_reject, no longer
follow, while §4.6's "nan fits no ... nat" reads the other way. Fix: drop
nan from nat, or add `requires !n.is_nan()`.
