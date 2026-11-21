# honki misses growth during construction reached through a callee's alias or a long lend chain

`honki/check/postuse.honk` (`grown_param`) finds a callee's growth of the
storage under construction only where the callee grows its reference
parameter directly or lends that parameter itself on, at most 4 calls
deep. `honki check` accepts each of these, which language §4.2 rejects
("During in-place element construction within an array, nothing may grow
that array ... Operations that cannot be proven to target distinct arrays
are rejected"):

```honk
fn f1(ws: u8[][>..]&) -> u8[>..] { let r .= ws; r.push("x"); return f"n"; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var ws: u8[][>..] = [];
    ws.append([f"a", f1(ws)]);
    print(f"{ws.len}");
}
import os;
```

nor `let r .= ws; return f6(r);` with `f6` pushing, nor a chain of six
calls each passing `ws` on (the same with two calls is rejected). Nor
`tests/errors_tc/holder_param_callee_grow.honk`: `ws.push(mk(H { r: ws
}))`, `mk` calling `g(v)`, which pushes through `id(v).r`, its by-value
holder's reference field: blocked by
`docs/findings/honki-call-result-field-root-open.md`, and mk's by-value
`v` given on must map each reference field to its own argument's root
(with `struct H2 { a: ..., b: ... }` and `H2 { a: ws, b: other }`, a
push through `v.b` grows other only, as
`tests/lifetimes/holder_param_summaries.honk` says). Nor, with a pool, `Pools::first().push(extra<Pools>())`
where `extra<G: Pools>()` pushes through `let Q .= G::first();`
(`grow_root` in `judge_grow` follows only a member's call itself). Fix:
follow what a reference parameter's local aliases grow and lend, with no
depth cut-off; add these as cases under `tests/errors_tc/`.
