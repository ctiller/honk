# Nested-function result verdicts no case pins

`honki/check/retterms.honk` (`root_term`, `names_captured`) now gives a
nested function's summary a term for each captured variable a returned
local's roots name, and `honki/check/retroots.honk` (`capt_other`) keeps
the outermost such variable as a `let`'s second root. In `main` with
`var bs: B[>..]`, `var cs: B[>..]`, `var ds: B[>..]` (`struct B { name:
u8[..8] }`), honki now rejects each of these at the clear (main's honki
accepts them), as language §7.5 and §9.2 (Return, Merged values)
with §5.1 rule 3 settle:

* `fn pick(c: bool) -> const u8[:] { var s: const u8[:] = cs[0].name[..]; if c { s = bs[0].name[..]; } return s; }`,
  `let P = pick(true);` then `bs.clear()`, or `cs.clear()`, while `P` is used;
* the same through `let rb .= bs;` captured and `s = rb[0].name[..]`;
* a recursive nested `pick(n)` (`s = pick(n - 1)` or `s = bs[0].name[..]`);
* the slot form of `tests/errors_tc/shrink_global_let_stale_slot.honk`
  with `let P = pick();` and the clear inside `for i in 2 { ... }`;
* a nested `pick` setting `s = bs[0].name[..]` in a generic
  `fn outer<T>(x: T)` that declares `bs` and clears it while `P` is used.

Each needs a reject case under `tests/errors_tc/`. Still accepted: a
`let` holds two roots, so with `if c == 1 { s = bs[0].name[..]; }` and
`if c == 2 { s = ds[0].name[..]; }` added to a `cs` view, `bs.clear()`
while `P` is used is accepted; and `twice() { s = bs[0].name[..]; };`
(`twice<{F}>` calling `F()` twice) in `pick` leaves `P` unrooted at `bs`.
