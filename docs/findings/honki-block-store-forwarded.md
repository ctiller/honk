# honki misses a block's store reached through another block

`honki/check/blockstore.honk` maps a block's store to the home only at a
call whose callee calls the block itself (`bs_edge`, `bs_atom`), and to
the variables of the function the call is in (`bs_home`). Language §5.1
rule 4 (`docs/design/language/05.1-grow-only-arrays.md`) and §7.6's
inlining reject both programs below at `arr.clear()`; `honki run` accepts
each and prints `99`, the reused storage:

```honk
struct H { r: i64&? }
fn each<{F}>(xs: i64[:]) { F(&xs[0]); }
fn outer<{F}>(xs: i64[:]) { each(xs) { q => F(q); }; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var arr: i64[>..] = [];
    arr.push(1);
    var h = H { r: null };
    outer(arr[..]) { p => h.r .= p; };
    arr.clear();
    arr.push(99);
    if h.r { print(f"{h.r}"); }
}
import os;
```

and the same with `fn twice<{F}>(n: i64) { F(n); F(n); }` and
`each(arr[..]) { p => twice(1) { i => h.r .= p; }; };` in place of the
call of `outer` (a block within a block).

Fix: carry a block's stores through the block calling it, and an inner
block's to the outer block's home; add both under `tests/errors_tc/`.
