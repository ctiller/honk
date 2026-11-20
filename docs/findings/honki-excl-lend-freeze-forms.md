# honki does not freeze what some excl lends hold

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): an `excl`
borrow's target "stays frozen while the holder is live", and §9.2 merges a
conditional's roots. honki misses two such holders:

* a field rebound by `d.r .= excl d.own;` (`d.r: excl u8[>..<]&`):
  `d.own` can still be read and assigned while `d.r` lives
  (`tests/errors_tc/construct_use_ref_field_pointee_local.honk` gets §4.4's
  "cannot use d.own in the value assigned to d.r" instead of "cannot use
  d.own: it is lent exclusively to d.r"; `let k = d.own.len;` right after
  the rebind is accepted);
* a conditional lend of a reference parameter's field, `let r: excl
  i64[>..]& = if c { excl z } else { excl pp.y };`: `pp.y` is not frozen
  (`tests/errors_tc/shrink_readback_param_merged.honk`, accepted).

`honki/check/lend.honk` (`note_freeze`) records a freeze of a whole local
that is not a reference (`local_at`), and a use is judged frozen by its
variable alone, so freezing `d` or `pp` would also reject uses of their
other fields.

Fix: record these freezes by field path and judge a use against it as
`paths_meet` in `honki/check/frozen.honk` does.
