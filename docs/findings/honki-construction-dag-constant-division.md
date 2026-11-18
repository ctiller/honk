# Nonzero constant division ordered as a checked step

`docs/design/language/04.2-construction-contexts.md` §4.2 orders a field
step that "performs a runtime `Check`"; `docs/design/language/06.2-integer-semantics.md`
§6.2 performs `Check::divide` on division by zero. `honki/check/fieldorder.honk`
treats every constant `/` and `%` as checked, so `P { b: 4 / 2, a: 5 }`
(struct `P { a: i64, b: i64 }`) is rejected with "field initializers
must follow declaration order", though `4 / 2` performs no check.

Fix: order a constant division only when its divisor evaluates to zero.
