# honki misses a callee's store of a view of a lent array into that array

`honki check` accepts this program, where `n` is read back out of
`nodes` after `link` stored `&ns[0]` into `ns[1].next`:

```honk
struct N { v: i64, next: N&? }
fn link(ns: excl N[>..]&) { ns[1].next .= &ns[0]; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var nodes: N[>..] = [];
    nodes.push(N { v: 1, next: null });
    nodes.push(N { v: 2, next: null });
    link(excl nodes);
    let n = nodes[1].next;
    nodes.clear();
    if n { print(f"{n.v}"); }
}
import os;
```

Language §9.5 read-back rule 2 (`docs/design/language/09.5-writability.md`:
"the compiler tracks all stores into `C`") roots `n` in `nodes`, and §5.1
rule 4 rejects the clear while `n` is used. With
`nodes[1].next .= &nodes[0];` written in `main` in place of the call,
honki rejects it ("cannot clear nodes while n is still used: it may hold
a reference or slice into it (§5.1)"). The call's store summary
(`honki/check/storesum.honk`, `honki/check/storeargs.honk`) leaves
`nodes`'s records without a root in itself.

Fix: at the call, root the argument's holder in itself when the callee
stores a view of a reference parameter's storage into that parameter;
the program above needs a reject case.
