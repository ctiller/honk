# `honki` narrows `if`/`match` literal operands before a non-resuming shift sibling

`docs/design/language/06.1-operators.md` (§6.1) and `06.4-control-expressions.md`
(§6.4) defer destination narrowing of adaptable operands when a sibling operand
does not complete.

`adapts` (`honki/check/floats.honk:332`) accepts `If` and `Match` of literals,
but `pure_adapt` (`honki/check/operators.honk:165`) does not, so
`fn f() -> u8 { (if true { 1024 } else { 2048 }) + (1 << (invoke() { return 69; })) }`
is still rejected with `constant 1024 does not fit u8`.

Fix: support `If` and `Match` in `pure_adapt`/`prepare_numeric` while preserving
left-to-right checking order for conditions and scrutinees, and add an
acceptance case.
