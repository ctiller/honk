# honki's spec integer arithmetic

`honki` evaluates spec and ghost integer arithmetic with overflow checks,
not mathematically as targets §5.1 says, and a `runtime_check()` claim
whose evaluation performs a `Check` passes: `assert x / z == 1` with
`z == 0`, and `assert (x + 1) as! i64 == 1` with `x == i64.max`, both
false (proofs §4.6), let the run go on. So `honki` passes
`tests/proofs/spec_nan_casts.honk` without evaluating its claims.
