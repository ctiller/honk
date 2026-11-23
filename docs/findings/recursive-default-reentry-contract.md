# honki abstains instead of trapping with `Check::stack` on unbounded parameter-default re-entry

Language §7.8 (`docs/design/language/07.8-recursion.md`) specifies that a
parameter default (§7.1) evaluated within an evaluation of the same default
re-enters a recursive cycle and performs `Check::stack` (§9.3).

For `fn solo(a: i64 = solo()) -> i64 { a }` called as `solo()`, `honki run`
(`honki/run/call.honk`, `default_reentry`) currently reports "not defined by
honki yet" (exit 2) past the stack/depth limit instead of performing
`Check::stack`. Update `honki/run/call.honk` to perform `Check::stack` and
add an acceptance case under `tests/runtime/`.
