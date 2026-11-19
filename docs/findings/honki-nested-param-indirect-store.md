# honki misses a nested function's parameter stored into a captured holder indirectly

`honki/check/nestcall.honk` (`call_arg_stores`) carries what a call gives
a nested function's parameter into a captured holder only where the
stored value names the parameter itself. Language §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`) and §7.5 reject the
clear in both forms below, as honk0 and honkc do; `honki run` accepts
each and prints `zzz`, the reused storage:

```honk
struct H { s: const u8[:] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: u8[>..] = [];
    a.append("abc");
    var h = H { s: "" };
    fn keep(p: const u8[:]) { let q = p; h.s = q; }
    keep(a[..]);
    a.clear();
    a.append("zzz");
    print(f"{h.s}");
}
import os;
```

and the same with `fn keep(p: const u8[:]) { fn inner(q: const u8[:]) { h.s = q; } inner(p); }`
(a store through a nested function of the nested function).
`tests/errors_tc/shrink_merged_readback_global.honk` stores this way:
nested `put(ns: N[>..]&)` binds `let h = &ns[1];` and stores `G = Box
{ n: r }`, `r` being `h` or `h.next`; honki accepts it, and `let h =
&ns[1]; G = Box { n: h };` too, but rejects `G = Box { n: ns[1] };` at
the clear (25:5). Fix: follow
the parameter through the body's locals and inner calls; add both under
`tests/errors_tc/`.
