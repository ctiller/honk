# Nested-function result roots drop a third captured root and miss block-argument writes

In `honki/check/retroots.honk` (`capt_other`) and `honki/check/retterms.honk`,
a `let` bound to a nested function's returned view still misses two cases that
language §5.1 rule 3 (`docs/design/language/05.1-grow-only-arrays.md`), §7.5,
and §9.2 reject:

1. **Three captured roots**: a `let` keeps only two roots, so with
   `var bs: B[>..]`, `var cs: B[>..]`, `var ds: B[>..]` (`struct B { name:
   u8[..8] }`) and `pick` starting from `cs[0].name[..]` with
   `if c == 1 { s = bs[0].name[..]; }` and `if c == 2 { s = ds[0].name[..]; }`,
   `honki check` accepts `bs.clear()` while `let P = pick(1);` is still used
   (`honk0` rejects it).
2. **Block-argument write**: with `fn twice<{F}>() { F(); F(); }` and `pick`
   running `twice() { s = bs[0].name[..]; };`, `honki` leaves `P` unrooted at
   `bs` (or misdiagnoses `return s;` instead of `bs.clear()`).

Fix: propagate all captured-variable roots into `xr` (not only `rname2`) and
trace block-argument writes into nested-function locals; add reject cases under
`tests/errors_tc/`.
