# honki evaluates a fill literal's value once per slot

`docs/design/language/04.2-construction-contexts.md` says of `[v; n]`
that "`v` is evaluated once (even if `n == 0`) and replicated".
`honki/run/eval.honk` (`ArrayLit`, a fixed array) and
`honki/run/array.honk` (`eval_arr_lit`, a non-fixed one) evaluate `v`
once per slot, and the latter not at all for `n == 0` unless `v` is
linear. With `tick()` counting its calls,
`let k: i64[3] = [tick(); 3]; var e: i64[>..] = [tick(); 0];`
then `print(f"{k} {e.len} {calls.load()}")` prints `[1, 2, 3] 0 3`
under `honki`; `honkc` prints `[1, 1, 1] 0 2`, as
`tests/codegen/fill_evaluation.honk` expects of its fills (that case is
held back by its line 51 first).

Fix: evaluate `v` once and copy it into each slot (`copy`'s deep copy,
§4.1, for what owns storage); for `n == 0`, evaluate and drop it.
