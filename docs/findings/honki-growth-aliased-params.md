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

Fix: treat a grown reference parameter as possibly the receiver's storage
when their types match and neither is `excl`; add the case under
`tests/errors_tc/`.
