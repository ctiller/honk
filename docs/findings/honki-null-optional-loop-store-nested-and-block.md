# honki misses null-optional loop stores via nested-function rebind or block literal

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`, Rebinding
and loops) and §3.8 (`docs/design/language/03.8-references.md`).

With `struct Cell { key: i64 }`, `struct K { r: Cell&? }`,
`var outer = K { r: null };`, `var h: K&? = null;`, and a loop declaring
`var loc: Cell[>..] = [Cell { key: 7 }];`, `honki/check/loopdest.honk` still
wrongly accepts:

* when `h` is rebound only by a nested function called in the loop
  (`fn seth() { h .= &outer; }`);
* when the store through `h` happens inside a block literal passed by the loop
  (`each() { j => let x = h; if x { x.r .= loc[0]; } };`).

Both store a reference to the loop-local `loc[0]` into `outer.r` on the second
iteration.

Fix: track nested-function rebindings of `h` and block-literal stores in
`honki/check/loopdest.honk`, and add rejection cases under `tests/errors_tc/`.
