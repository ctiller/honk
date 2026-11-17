# honki treats immutable value parameters as mutable

`docs/design/language/07.1-declarations-and-generics.md` makes parameters
immutable `let` bindings unless declared `var`. At `dbbb12b1`, honki accepts
and prints `11` for this program; honk0 rejects the assignment at 2:26:

```honk
import os;
fn next(n: i32) -> i32 { n += 1; n }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{next(10)}"); }
```

`honki/check/call.honk` binds every by-value function parameter as mutable.
`honki/check/effects.honk` does the same for handler parameters and member
parameters. A nested function capturing a handler's immutable parameter can
also assign it; checking its body alone does not repair the binding's rights.

Preserve the declaration's `is_var` for value bindings and captured bindings;
retain the separate writability rules for referenced storage. Add rejection
cases with `var` counterparts for ordinary functions, handlers, and members.
