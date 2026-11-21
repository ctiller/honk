# honki rejects owner lends and nested rebinds no case pins

Main accepted each program below; honki now rejects it at the call or
shrink shown, and each needs a reject case under `tests/errors_tc/`.

With `root struct S { first: i64[>..<], second: i64[>..<] }` and `fn
use(s: excl S&)` (`docs/design/language/05.1-grow-only-arrays.md`, shrinks
across calls: the callee's body is not consulted; §3.4: each component a
storage of its own), `honki/check/rootstruct.honk` (`comp_call_shrinks`):
1. `var s = S { [1], [2] }; let r .= s.first[0]; use(excl s);
   print(f"{r}");`, `use` clearing `s.first`, or only `s.second`: "cannot
   call use: it shrinks first while r is still used".
2. The same inside `fn relay(s: excl S&)`, through `let q: excl S& =
   excl s` with `r .= q.first[0]`, and with a generic `S<T>`.

With `var gs: Cell[>..<]& = arr`, `var e: Cell& = arr[0]` and another
array `spare` (§7.5, §9.2, §9.6, §9.7), `honki/check/nestrefs.honk`:
3. `fn aim() { e .= spare[0]; } aim(); spare.clear(); print(f"{e.v}");`:
   "cannot clear spare while e ... is still used"; also through `fn
   twice() { aim(); }`, with the rebind under an `if` in `aim`, and in
   `for i in 0..2 { spare.clear(); spare.push(...); print(f"{e.v}");
   aim(); }` (at the clear).
4. `fn fill() { spare = [Cell { v: gs[0].v }]; }` or `fn fill() {
   spare.clear(); print(f"{gs.len}"); }` called after `gs .= spare;`:
   "cannot call fill: it shrinks spare while gs is still used".

Main also accepted this one, which honki now rejects though it is valid,
and it needs an ok case: `fn back() { gs .= arr; }`, `aim(); back();
fill();` with `fill` as in 4 (a nested rebinding adds a root and never
replaces one); the direct `gs .= spare; gs .= arr; fill();` is accepted.
