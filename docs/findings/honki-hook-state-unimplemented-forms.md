# `honki` still reports "does not define this yet" on four capability-state store forms

`honki/check/hookstore.honk` and `honki/check/hookapply.honk` judge
capability-state stores through function and `format` parameters (pinned
by `tests/lifetimes/hook_state_same_depth_ok.honk` and
`tests/errors_tc/hook_state_*_reject.honk`), but still report "does not
define this yet" (exit 2) for four forms (§9.2, §5.1):

* state owned by the handler (`handler Own(var g: u8[>..])`);
* a handler instance installed by a caller rather than in the same
  function;
* a capability-state value stored through an intermediate local
  (`let q = B::bytes()[1..]; p = q;`);
* a destination slot returned by another call's result.

Fix: extend `hookstore.honk` / `hookapply.honk` to judge these four
forms and add rejection cases under `tests/errors_tc/`.
