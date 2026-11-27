# honki abstains at run time on unbounded recursive parameter defaults

`docs/design/language/07.8-recursion.md` specifies that a parameter default
evaluated within an evaluation of the same default performs `Check::stack`,
and that recursive cycles returning non-fixed-size values cannot land in a
temporary.

Uncovered cases from `honki/check/call.honk`:
1. `fn solo(a: i64 = solo()) -> i64 { a }` called as `solo()` under a
   `with Check` handler: `honk0 run` traps via `Check::stack`, while
   `honki run` exits 2 with `"not defined by honki yet"`.
2. `fn f(s: u8[] = f()) -> u8[] { s }` called as `f()`: `honk0 check`
   rejects at the recursive default call (§7.8 non-fixed-size temporary),
   while `honki check` accepts and `honki run` exits 2 with
   `"not defined by honki yet"`.

See also `docs/findings/recursive-default-reentry-contract.md`. Add
acceptance coverage under `tests/` once `honki` defines these verdicts.
