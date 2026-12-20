# What does `become` do inside a block literal?

§7.12 (`docs/design/language/07.12-tail-calls.md`): "`become` ends the path
it is on, as `return` does", and "`become` cannot appear inside a `with`
region of the same function, whose handler would end before the call, or
inside a `defer` block."

§7.6 (`07.6-static-function-values.md`): "A plain `return` statement inside a
block literal is lexical: it returns from the **named function the block is
written in**, not from the higher-order function executing the block".

Neither says which function a `become` in a block literal ends, or whether
the receiver's `with` around the block's call (effects §3.4) counts as a
`with` region of the same function. honki says "honki does not define this
yet: become here" for both programs below.

```honk
import os;
fn each<{F: fn()}>() { F(); }
fn h(x: i64) -> i64 { x + 7 }
fn go(n: i64) -> i64 {
    each() { if n == 7 { become h(n); } };
    3
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{go(7)} {go(1)}");
}
```

```honk
import os;
capability Emit { fn emit(v: i64); }
fn collect<{F: fn() / { Emit }}>() -> i64 {
    var total = 0;
    with Emit { fn emit(v: i64) { total += v; } } { F(); }
    total
}
fn h(x: i64) -> i64 { x + 7 }
fn go(n: i64) -> i64 {
    let t = collect() { if n == 7 { become h(n); } Emit::emit(1); };
    t - 2
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{go(7)} {go(1)}");
}
```

Question: which function does a `become` in a block literal end, if it may
appear there at all?
