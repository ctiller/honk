# honki calls a block fn its variable hides

`variable_called` in `honki/check/nested.honk` returns false whenever the
block holds a nested fn of the name at the variable's depth, so `let q =
1; fn r() -> i64 { q() } fn q() -> i64 { 9 } r()` prints 9 and `fn k() ->
i64 { 5 } let k = 2; k()` prints 5; language §11.1 makes both names the
variable at the call, as honk0 and honkc report. Fix: the fn wins only
when it is in scope at the call and declared after the variable.
