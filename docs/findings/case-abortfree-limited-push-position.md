# Limited-array rejection points at a valid push

`tests/errors_tc/checkfree_limited_push.honk` expects a capacity diagnostic
at line 17, column 7, the first `a.push(1)` into an empty `i64[..2]`.
The second push also fits; only `a.push(3)` at line 19 exceeds capacity,
as the case's own comment says.

`docs/design/language/10-compilation-model.md` §10.5 requires automatic
discharge for constant capacities within limited extents. Rejecting the
first push would therefore contradict the specified automation floor.
`docs/rules/testing.md` requires rejection coordinates at the rejected
operation. Fix the oracle to name the third push; keep the rejection and
the capacity-two program unchanged. No compiler run is needed to establish
this source-coordinate mismatch.
