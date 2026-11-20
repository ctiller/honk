# honki does not freeze what an excl lend to a field holds

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): an `excl`
borrow's target "stays frozen while the holder is live". honki misses it
for a field rebound by `d.r .= excl d.own;` (`d.r: excl u8[>..<]&`):
`d.own` can still be read and assigned while `d.r` lives
(`tests/errors_tc/construct_use_ref_field_pointee_local.honk` gets §4.4's
"cannot use d.own in the value assigned to d.r" at 27:17 instead of
"cannot use d.own: it is lent exclusively to d.r"; `let k = d.own.len;`
right after the rebind is accepted).

`honki/check/lend.honk` (`note_freeze`) records freezes only for a `let`
or `var` holder (a local), and the case's §4.4 error is reported while
the assignment is checked (`honki/check/wholeassign.honk`), before the
function's freezes are judged (`judge_freeze` in
`honki/check/carried.honk`, after the body).

Fix: record a freeze at a field's `.=` of an `excl` lend, with the
holder and the target as field paths (as `frozen.honk`'s
`freeze_ref_paths` and `use_place` do for a target path), judge uses of
`d` against both paths, and report a use the freeze covers before §4.4's
rule; `let k = d.own.len;` then needs a reject case.
