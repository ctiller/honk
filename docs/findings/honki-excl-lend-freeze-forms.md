# honki does not freeze what some excl lends hold

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): an `excl`
borrow's target "stays frozen while the holder is live", and §9.2 merges a
conditional's roots. honki misses three such holders:

* a field rebound by `d.r .= excl d.own;` (`d.r: excl u8[>..<]&`):
  `d.own` can still be read and assigned while `d.r` lives
  (`tests/errors_tc/construct_use_ref_field_pointee_local.honk` gets §4.4's
  "cannot use d.own in the value assigned to d.r" instead of "cannot use
  d.own: it is lent exclusively to d.r"; `let k = d.own.len;` right after
  the rebind is accepted);
* a conditional of excl lends, `let g: excl Rec& = if c { excl a } else {
  excl b };`: `a` is not frozen
  (`tests/errors_tc/shrink_class_pair_merged_struct.honk` is rejected at
  27:23 for the lend beside it, not at its use of `a` at 27:10), nor
  `pp.y` in `tests/errors_tc/shrink_readback_param_merged.honk`
  (accepted);
* a chain of excl fields `ww.h.r` reached by a call lending `excl ww`
  (`tests/coverage/tcb_callee_shrink_nested_excl_field_live.honk`,
  accepted).

Fix: record a freeze (`honki/check/lend.honk`, `note_freeze`) for a
field's excl rebind, for each branch of a conditional lend, and through
excl fields a lent holder reaches.
