# honki misses a nested function's store or shrink called from a block

`honki/check/blockstore.honk` carries a block's stores and shrinks to the
call binding it only where the block's own text stores or shrinks
(`bs_may_store`, `bs_store`, `bs_shrink`). Language §5.1 captured locals
and rule 4 (`docs/design/language/05.1-grow-only-arrays.md`) with §7.6's
inlining reject both programs below, as honki does when the nested
function is called directly; `honki run` accepts them (the first prints
`99`, the reused storage; the second `1 2 3`):

```honk
struct H { r: i64&? }
fn each<{F}>(xs: i64[:]) { F(&xs[0]); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var arr: i64[>..] = [];
    arr.push(1);
    var h = H { r: null };
    fn put(p: i64&) { h.r .= p; }
    each(arr[..]) { p => put(p); };
    arr.clear();
    arr.push(99);
    if h.r { print(f"{h.r}"); }
}
import os;
```

and, with `fn each<{F}>(n: i64) { for i in n { F(i); } }`,
`fn popit() { arr.pop(); }` and `for x in arr[..] { each(1) { i =>
popit(); }; print(f"{x}"); }` over `var arr: i64[>..<] = [1, 2, 3];`.

Fix: count a block's calls of nested functions among its stores and
shrinks; add both under `tests/errors_tc/`.
