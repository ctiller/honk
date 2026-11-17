# A member tail call escapes its caller

`docs/design/03-effects-and-lowering.md` §3.1 makes a `fn` member a function
body, and `docs/design/language/07.12-tail-calls.md` makes its `become` call
produce that function's result. This program should print `25` and exit 0:

```honk
import os;
capability Read { fn get() -> i64; }
fn result() -> i64 { 25 }
handler H() for Read { fn get() { become result(); } }
program main(args: const u8[:][:]) -> i64 / { Stdio, Foreign } {
    with H() { print(f"{Read::get()}"); }
    0
}
```

Both main `8322dc30` and `2c032591` accept it but interpret it with no
stdout and status 25. An otherwise equivalent i32 member and unit program
at `2c032591` also loses the print; its admitted native run prints `25`.

`honki/run/effects.honk` propagates the member's pending tail-call outcome
past its call site. Complete the tail call at the member boundary while
preserving nonlocal exits and deferred work; retain cases that observe the
caller's continuation and result.
