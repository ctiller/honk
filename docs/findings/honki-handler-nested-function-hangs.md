# A nested function in a handler member hangs in honki

`docs/design/language/07.5-nested-functions.md` allows nested functions to
capture enclosing variables. `docs/design/05-reference-semantics.md` requires
honki to interpret accepted programs. This program should print `17` and exit:

```honk
import os;
capability Value { fn read() -> i32; }
handler Answer(n: i32) for Value {
    fn read() { fn captured() -> i32 { n } captured() }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with Answer(17) { print(f"{Value::read()}"); }
}
```

At main `393166b6`, honki `check` exits 0, but `run` produces no output and
exceeds a five-second timeout; honkc prints `17` and exits 0. The larger
handler-shadowing case also exceeds ten seconds in honki. Replacing the
nested call with a direct read of `n` finishes normally.

`honki/check/effects.honk` checks named handler bodies after the ordinary
function-checking loop in `honki/check/call.honk`. Nested functions created
there need their bodies checked and captures bound to the member's frame;
`honki/check/nested.honk` currently models an enclosing function by `g.cur`,
which named handlers set to -1. Repair the checker and interpreter together,
with acceptance cases for captured reads, writes, and multiple installations.
