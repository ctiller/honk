# Flow-fact verdicts honki gives that no case pins

`honki/check/storesum.honk` (`store_from_at`) now records a nested
function's store of `r[..]`, where `r` is a captured reference to an
array, resolved by declaration (`captured_arr_ref` in
`honki/check/nestsum.honk`), as a store of a view into what `r` names.
Language §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`)
and §7.5 settle the rejections this gives; only
`tests/errors_tc/shrink_copy_readback_loop_nested.honk` pins one. With
`struct H { s: const u8[:] }`, `var h = hs[0];` and
`fn keep() { h.s = out[..]; }` in `fn emit(out: excl u8[>..]&, hs: H[:])`,
honki rejects, where main's honki accepts:

* `keep(); out.clear(); print(f"{h.s}");` (no loop);
* the same with `keep` recursive (`fn keep(n: i64) { if n > 0 { keep(n - 1); } h.s = out[..]; }`);
* `for i in 0..2 { keep(); out.clear(); print(f"{h.s}"); }`;
* the listed case's loop written with `while` or `loop`;
* `var r .= out; fn keep() { h.s = r[..]; } r .= other; keep(); other.clear(); print(f"{h.s}");`.

Each needs a reject case under `tests/errors_tc/`. The store into a
holder declared outside a block of `let r .= loc;` (`loc` local to the
block) is still rejected at the same place, now naming `loc` rather
than `r`.
