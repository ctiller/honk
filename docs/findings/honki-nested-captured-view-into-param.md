# honki misses a block storing a captured view into storage it is handed

Language §7.6 (`docs/design/language/07.6-static-function-values.md`)
and §9.2: a block's free variables obey root tracking, so a view of a
captured local that the block stores into what it is handed must
outlive that storage at each call. honki accepts (`honki check` exits 0,
`honki run` prints `1`):

```honk
struct H { s: const u8[:] }
fn each<{F}>(h: H[>..]&) { F(h); }
fn both<{F}>(h: H[>..]&) { var mine: H[>..] = []; each(mine, F); each(h, F); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var hs: H[>..] = [];
    {
        var t: u8[>..] = "abc";
        both(hs) { h => h.push(H { s: t[..] }); };
    }
    print(f"{hs.len}");
}
import os;
```

`each(h, F)` stores a view of `t` in `hs`, which outlives `t`. One
level is enough: `each(hs) { h => h.push(H { s: t[..] }); };` in place
of the call of `both` is accepted too, while `hs.push(H { s: t[..] });`
there is rejected at 8:24 with the message the case expects.
`tests/errors_tc/spec_depth_init_block.honk` writes the same in a global
initializer and expects "storing a reference rooted at t, which does
not outlive the destination"; honki stops at 25:39 with "honki does not
define this yet: a function written in a global initializer naming its
local where a reference may be stored past it"
(`honki/check/globals.honk`, `init_capture_ok`).

Fix: judge such a store at each call of the block, through the
functions it is handed to: `honki/check/blockstore.honk` `block_stores`
carries a block's store through its parameter into the caller's holder
(`bs_into`) with no depth check and no position (`Prog.bstore` records
none; the case expects the store's, 25:39). Then lift the abstention for it: it comes
from the block's reference parameter `h` and its result, not typed yet
where it names `t` (`init_capture_ok`: each function out to the
initializer takes and returns no reference), and stays until honki
rejects the function-body form above.
