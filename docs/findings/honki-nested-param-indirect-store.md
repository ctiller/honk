# honki misses a nested function's parameter stored into a captured holder through a copy, a `var` or an inner call

`honki/check/nestcall.honk` (`call_arg_stores`) carries what a call gives
a nested function's parameter into a captured holder where the stored
value names the parameter, or gives whole a one-name `let` of the body
bound by `&` of a place, `.=` or a written reference, optional reference
or slice type that leads back to a `&` naming it
(`honki/check/bodylet.honk`). Language §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`) and §7.5 reject the
clear in each form below; `honki run` accepts each and prints `zzz`, the
reused storage:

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

and the same with `let q: const u8[:] = p[0..];`, or with
`fn inner(q: const u8[:]) { h.s = q; } inner(p);` (a store through a
nested function of the nested function). In
`tests/errors_tc/shrink_merged_readback_global.honk`'s `main`, honki also
accepts (printing `91`) `put` written `let h: N& = ns[1]; G = Box { n: h };`,
or `let h = &ns[1]; var r: N& = OTHER; r .= h; G = Box { n: r };`, or the
case's `put` body `let h = &ns[1]; G = Box { n: h };` called from a nested
`fn mid() { put(NODES, true); }` (with `G = Box { n: ns[1] };` there it
rejects the clear). Fix: follow the parameter through copies, `var`
locals and inner calls; add these under `tests/errors_tc/`.
