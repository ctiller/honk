# Cases in forms §4.8 forbids that the lag finding omits

`docs/findings/evidence-placement-reference-lag.md` does not list these
(`docs/design/04.8-evidence-scope.md`):

- function evidence with no `ensures`:
  `tests/proofs/demand_bodiless_by_ok.honk` (`f`),
  `tests/tools/check_sorry_shadowed.honk` (`over`), and `write` in
  `tests/proofs/demand_codec.honk` (listed only under blocks);
- `1 by {..}` covering nothing:
  `tests/errors_tc/proof_by_reads_unassigned.honk`,
  `tests/proofs/demand_ghost_unimplemented_reject.honk`.

Fix: add them there, then restate them with the others.
