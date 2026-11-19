# honki misses a nested function storing a captured view into its parameter

Language §7.5 (`docs/design/language/07.5-nested-functions.md`) and §9.2:
a nested function's free variables obey root tracking, so a view of a
captured local stored into what a reference parameter names must outlive
what each call gives that parameter. honki accepts (`honki check` exits
0):

```honk
struct H { s: const u8[:] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var hs: H[>..] = [];
    {
        var t: u8[>..] = "abc";
        fn put(h: H[>..]&) { h.push(H { s: t[..] }); }
        var mine: H[>..] = [];
        put(mine);
        put(hs);
    }
}
import os;
```

`put(hs)` stores a view of `t` in `hs`, which outlives `t`. In a global
initializer `honki/check/globals.honk` (`init_capture_ok`) abstains on
exactly this shape, so `tests/errors_tc/spec_depth_init_nested_fn.honk`,
`spec_depth_init_named_value.honk` and `spec_depth_init_block.honk` stop at
"honki does not define this yet"; lifting that abstention makes all three
accepted.

Fix: record such a store against the parameter in the nested body, judge
it at each call (and where the function or block is handed on, as
`honki/check/nestcall.honk` does for a captured destination), then lift
the abstention.
