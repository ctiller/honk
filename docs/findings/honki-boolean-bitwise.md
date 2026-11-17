# Reference checker admits boolean bitwise operands

`docs/design/language/06.1-operators.md` restricts bitwise operators to
integer types. `honki/check/operators.honk` instead accepts `bool` operands
for `&`, `|`, and `^`.

```honk
import os;
fn bits(x: bool, y: bool) -> bool { x & y }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{bits(true, false)}");
}
```

The reference interpreter built from `f7f19d0d` accepts this and prints
`false`; honk0 rejects `&` at 2:37 with `bitwise operator requires integer
operands, got bool and bool` when the example's function is line 2.

Remove the boolean exception and cover all three operators with rejection
cases and integer counterparts.
