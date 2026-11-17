# A member's lexical return retains a pending operand

`docs/design/language/07.6-static-function-values.md` makes a block's return
lexical; `honki/run/effects.honk` consumes that return without discarding
operands pending in the member. This program should print `47 47 105`:

```honk
import os;
fn go<{F}>(n: i32) -> i32 { F(n); 100 }
capability C { fn get(n: i32) -> i32; }
handler H() for C {
    fn get(n) { 5 + go(n) { v => if v > 0 { return 40; } 0 } }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H() { print(f"{7 + C::get(1)} {C::get(1) + 7} {C::get(0)}"); }
}
```

At `5486c90e`, the interpreter exits 0 and prints `45 47 105`; the
bootstrap compiler's run exits 0 and prints `47 47 105`. Main `10bbf2c0`
already fails this input, exiting 4 with `honki: break or continue`.

Normalize the member's returned value to its entry value-stack base before
turning the lexical return into normal completion; keep the caller's pending
operands and discard the member's.
