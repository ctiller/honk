# Arithmetic rejects a non-resuming operand

`docs/design/language/07.3-returns-and-placement.md` gives a value construct
that cannot complete any destination type, but `honki/check/operators.honk`
rejects a non-resuming higher-order call as an arithmetic operand:

```honk
import os;
fn go<{F}>() -> i32 { F(); 100 }
capability C { fn get() -> i32; }
handler H() for C { fn get() { 5 + go() { return 40; } } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H() { print(f"{7 + C::get()} {C::get() + 7}"); }
}
```

Reference interpreters built from `10bbf2c0` and `5486c90e` both exit 1 with
`operator + cannot be applied to i64 and never`. The bootstrap compiler's
run and its strict C99 ASan/UBSan executable both print `47 47` and exit 0
(leak detection disabled because the sandbox cannot run it).

Propagate noncompletion through arithmetic rather than requiring a numeric
value from an operand that never produces one.
