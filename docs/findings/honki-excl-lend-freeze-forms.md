# honki does not freeze what an excl lend to a field holds

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): an `excl`
borrow's target "stays frozen while the holder is live". honki records
freezes only for a `let` or `var` holder (`note_freeze` in
`honki/check/lend.honk`), so after `d.r .= excl d.own;` (`d.r: excl
u8[>..<]&`), with `d.r` used later, `let k = d.own.len;` is accepted. It
needs a reject case.

A whole assignment through `d.r` reports its right-hand side's use of
`d.own` as frozen ("cannot use d.own: it is lent exclusively to d.r", §4.4:
"reported as that use"; `field_lend` in `honki/check/wholeassign.honk`)
only where the `.=` is the last statement naming `d` before it and no call
lies between (also a `.=` under `if c { ... }`, where the field may hold
the lend: main gave §4.4's wording there; no case pins it); with `let k = d.n;` between, honki gives §4.4's own "cannot
use d.own in the value assigned to d.r: d.own may refer to d.r" instead.

Fix: record a freeze at a field's `.=` of an `excl` lend, with the holder
and the target as field paths (as `honki/check/frozen.honk`'s
`freeze_ref_paths` and `use_place` do for a target path), and judge uses
of `d` against both paths (`judge_freeze`, `honki/check/carried.honk`).
