# Named handler returns use another function's result type

`docs/design/03-effects-and-lowering.md` §3.1 makes a `fn` handler member's
body a function body. Both main `0056ec90` and `1d4aa284` reject this valid
program at 3:48 with "expected a value of type (), got i32"; `honkc check`
accepts it:

```honk
import os;
capability Read { fn get() -> i32; }
handler H(n: i32) for Read { fn get() { return n; } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H(42) { print(f"{Read::get()}"); }
}
```

`honki/check/effects.honk`'s `check_member_body` sets the member's control
context but not `g.ret`, which `honki/check/stmt.honk` uses for ordinary
returns. Save and restore the enclosing return context, use the member's
result type, and retain a case with an explicit return and a different
entry-point result type. Also ensure the interpreter treats a member's
ordinary return as completion of that member.
