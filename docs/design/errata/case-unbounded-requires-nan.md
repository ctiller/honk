# unbounded_requires_found_ok assumes a false requires

`tests/proofs/unbounded_requires_found_ok.honk` has `requires forall k:
int, k * k >= 0`, false at `k = nan` (proofs §4.6), so its sorry assumes a
false obligation and compiled code owes nothing past it (§4.1); its stdout
42 no longer follows. Fix: `forall k: int, k.is_nan() || k * k >= 0`, or
quantifiers that exclude nan.
