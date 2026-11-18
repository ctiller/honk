# honki misses growth during construction through a second parameter that may alias the receiver

`honki/check/growth.honk` matches the storage a callee grows against the
one under construction by root, so two reference parameters count as
distinct. They may alias (language §9.6: append and write borrows "may
alias their owner and each other"), and §4.2
(`docs/design/language/04.2-construction-contexts.md`) rejects
"Operations that cannot be proven to target distinct arrays". `honki run`
accepts this and prints `q` then `n`, the push landing inside the element
being built:

```honk
fn h(a: u8[][>..]&, b: u8[][>..]&) { a.push(f1(b)); }
fn f1(ws: u8[][>..]&) -> u8[>..] { ws.push(f"q"); return f"n"; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var x: u8[][>..] = [];
    h(x, x);
    for s in x { print(f"{s}"); }
}
import os;
```

The fix this finding first proposed (any two non-excl reference
parameters of one type may alias) contradicts
`tests/lifetimes/construct_grow_ok.honk`, which accepts
`fn f(x: i64[>..]&, y: i64[>..]&) { x.append(mk(y)); }` when every call
site passes distinct arrays. The reviewed cases settle the rule by call
site instead: parameters a call site passes one array to (or arrays it
cannot tell apart) share a root class, and the growth is reported in the
callee (`tests/errors_tc/construct_grow_class.honk`, `h(x, x)` here, and
`construct_grow_class_inexact`, `construct_grow_inexact_same_type`,
`construct_grow_contents_rebound`, all in `tests/baseline/honki.txt`).
Fix: implement those classes in `honki/check/postuse.honk` (`mapped`);
this example is then `construct_grow_class`'s.
