# Signed compound remainder checksums use obsolete arithmetic

`tests/codegen/loop_invariant_compound_divisors.honk` expects signed-loop
checksums inconsistent with truncating remainder in
`docs/design/language/06.2-integer-semantics.md` §6.2. Both signs of divisor
encounter negative dividends.

For its `signed(30, d, dv)`, independently evaluating each iteration with
`q = trunc((i * 7919 - 50000) / d)`,
`r = x - trunc(x / d) * d` for `x = i * 104729 - 50000`, and
`s = (s * 31 + q + r) mod 2^64` gives:

| d | Required checksum | Current oracle |
|---|---:|---:|
| 7 | 239017321385674032 | 8766336517264406153 |
| -7 | 13415504155520819426 | 3496079277689999931 |

The `d = 1` and `d = 1000` checksums remain correct. Update these two
expected lines; retain the comparisons against ordinary division/remainder
and the zero-divisor failure. Changing `%=` to satisfy the old checksums
would violate the current arithmetic contract.
