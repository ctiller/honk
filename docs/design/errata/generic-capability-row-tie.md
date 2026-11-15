# A tie among a written row's instantiations has no stated winner

Effects §3.1 sends a tie between instantiations to the innermost `with`, but
names no winner when the tied instantiations come only from the function's
written row: `fn f() / { Emit<bool>, Emit<i64> } { Emit::count() }`, called
under `with Emit<bool>` and an inner `with Emit<i64>`, prints 7 in `honki`
(first in the row) and 9 in `honkc` and `honk0` (the handler innermost at
the call). Fix: the tie goes to the instantiation whose handler is
innermost where the call runs; state it, make `honki` follow, add a case.
