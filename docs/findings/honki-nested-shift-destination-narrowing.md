# An exiting shift still narrows its sibling to the result destination

`docs/design/language/07.3-returns-and-placement.md` lets a construct that
cannot complete take any destination type. In `honki/check/operators.honk`,
the branch for two adaptable operands still propagates that destination
before discovering that a nested shift cannot complete:

```honk
import os;
fn invoke<{F}>() -> i32 { F(); 123 }
fn f() -> u8 { 1024 + (1 << (invoke() { return 91; })) }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f()}"); }
```

The reference rejects line 3, column 16 with `constant 1024 does not fit u8`;
both compilers print `91`. Swapping the addition's operands lets the reference
print `91` too. Check the surviving operand independently of the destination
when either adaptable operand cannot complete.
