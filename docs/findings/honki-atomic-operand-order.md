# honki reads an atomic before it evaluates the operation's arguments

What the spec says:
- `docs/design/language/02-lexical-structure.md` §2.5: "Evaluation order is left-to-right everywhere: operands, arguments, and field initializers".
- `docs/design/language/11.1-modules-and-globals.md` §11.1: an atomic's operations "are sequentially consistent", and `add` and `exchange` "return the old value".

What honki does: `eval_atomic` (honki/run/globals.honk) reads the global's value first and evaluates the arguments after it. An argument that changes the same atomic is then lost. honki prints `0 10` and `10 false 11`:

```honk
import os;
atomic n: i64 = 0;
program main() / { Stdio, Foreign } {
    let a = n.add(n.add(1) + 10);
    print(f"{a} {n.load()}");
    let o, s = n.compare_exchange(11, n.exchange(11));
    print(f"{o} {s} {n.load()}");
}
```

honkc prints `1 11` and `11 true 11` (the IR and x64 backends): the inner operation runs first, and the outer one reads the value it left, in one step with its own write.
