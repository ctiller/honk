# honki is stuck when a callee copies a limited array given as a slice

`honki/run/array.honk`'s `convert` retypes an `Arr` cell given for a slice
parameter as the slice (language §3.10), which fixed this for grow-only
arrays (`tests/runtime/slice_parameter_local_copy.honk`). A limited array
(`docs/design/language/05.3-limited-arrays.md` §5.3) given the same way
is still stuck: with `fn len3(s: const i64[:]) -> i64 { let c = s; return
c.len; }`, `var ll: i64[..5] = [1, 1]; let q = len3(ll); print(f"{q}
{ll}");` is stuck in `honki` (honk0: `2 [1, 1]`); without the local copy
it prints `2 [1, 1]`. Passing it to `fn poke(s: i64[:]) { var c = s;
c[0] = 99; }` is stuck likewise (honk0: `[99, 1]`).

Fix: give a limited array the same view conversion; add a case.
