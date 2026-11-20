# honki renders an array element's field through a by-reference hook wrongly

Language §3.7 (`docs/design/language/03.7-strings.md`): a format overload
taking `T&` is handed the storage the value lies in. `honki run` prints
garbage for an element's field so rendered, a different value each time:

```honk
struct P { k: i64 }
struct W { n: i64, p: P }
fn format(out: u8[>..]&, p: P&) { format(out, f"P({p.k})"); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { var ws: W[>..] = [];
    ws.push(W { n: 1, p: P { k: 6 } });
    print(f"{ws[0].p}");
    print(f"{ws[0].p}");
}
import os;
```

prints `P(9)` and `P(13)`; a local's `v.p` prints right. The path is
`honki/run/text.honk`'s place branch (a hook taking a reference, handed
`place(...)` of the part).

It gates `honki-assigned-literal-location.md`'s fix: rooting an assigned
literal at its place (with the by-value hook rejection of §3.9 added in
`honki/check/formats.honk`) makes
`tests/errors_tc/format_self_relative_by_value.honk` pass, but lets
`tests/codegen/render_self_relative_hooks.honk` run into this bug
(`S(30,2)` for `S(3,6)`) where it was not defined.

Fix: find why the place differs (an element of a grow-only array), then
land that fix.
