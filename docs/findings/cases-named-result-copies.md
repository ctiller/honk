# The reference checker does not preserve copying semantics for two locals

`docs/design/language/07.3-returns-and-placement.md` checks different
locals returned from distinct branches as copies. Optional copy avoidance
must preserve validity and behavior, including deferred actions (§6.6).

`tests/errors_tc/named_result_two_locals.honk` returns either of two arrays
whose elements contain self-relative references. Copying either is forbidden
by §3.9, but the reference checker accepts it. `honki/check/nrvo.honk`
returns -2 for multiple locals without checking those return copies.

`tests/codegen/named_result_two_locals_copy_semantics_ok.honk` returns a
copyable array before a defer writes its local source. Its oracle is `1 2`;
the reference interpreter prints `99 2`, changing an already-completed result.
`tests/codegen/named_result_two_locals_tail_copy_ok.honk` reproduces the
same mismatch when the second return is the function's tail. Snapshot a
non-guaranteed result before running defers. Preserve guaranteed
placement for the one-local case and independent rvalues, covered by
`tests/codegen/named_result_independent_return_ok.honk`.
