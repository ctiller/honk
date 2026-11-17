# A block's lexical return does not complete its handler member

`docs/design/03-effects-and-lowering.md` §3.1 gives a `fn` member a function
body, and `docs/design/language/07.6-static-function-values.md` makes a
block's plain return lexical. This program should print `12`:

```honk
import os;
fn invoke<{F}>() -> i32 { F(); 99 }
capability Read { fn get() -> i32; }
handler H() for Read { fn get() { invoke() { return 12; }; 7 } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H() { print(f"{Read::get()}"); }
}
```

Both main `8322dc30` and `2c032591` interpret it with no stdout, status 4,
and `honki: break or continue`. The self-built compiler's admitted native
run prints `12` and exits 0. The same block inside an ordinary nested
function of the member works in both interpreters.

Trace the lexical target through `honki/check/stmt.honk` and
`honki/run/effects.honk`; a return to the member must complete that member
without losing its value or escaping its caller. Retain this case and
nested-function and inline-member counterparts.
