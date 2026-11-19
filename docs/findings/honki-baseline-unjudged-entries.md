# honki's suite never checks a baseline entry for a case it does not judge

`docs/rules/testing.md` has honki judge a proof-phase rejection only by
its `witness`, and says a listed case that passes fails a full run "so a
baseline only shrinks". `honki/driver/suite.honk` (`test`) skips a case
it does not judge (verdict 3: a tool case, a helper, a proof-phase
rejection without `witness` and without `--search`) before looking it up
in `tests/baseline/honki.txt`, so an entry for such a case is never
reported, failing or passing.

Evidence: `tests/proofs/array_move_from_value_reject.honk` and
`tests/proofs/nested_slice_from_end_reject.honk` have no `witness`; `honki test` skips them like the 261
other witness-less proof cases, and `honki test --search` finds the
witness `main()` for each (the run records the assertion at the case's
line and column false). A baseline entry for such a case is never
checked, so it can stay listed after the case passes.

Candidate options: the suite reports a listed case it does not judge
(as "listed but not judged", failing the run); or `testing.md` says
`honki.txt` lists only cases honki judges and a gate checks it.
