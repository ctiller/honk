# Captured values fail to shadow local types

`docs/design/language/11.1-modules-and-globals.md` makes a later `let`
hide a type of its name; `docs/design/language/07.5-nested-functions.md`
resolves captures where the function is declared. This program must print
`31` then `43`:

```honk
import os;
program main() / { Stdio, Foreign } {
    struct x { n: i64 }
    let x = 31;
    let x = {
        fn read() { print(f"{x}"); }
        read();
        43
    };
    print(f"{x}");
}
```

The reference interpreter built from both `20de49cf` and `5cd7dad1`
rejects the captured `x` at 6:30 with `x is a type, not a value` and
exits 1. Both changed compilers print `31\n43\n` and exit 0. The same
error occurs when `let x = 31;` is inside the initializer before `read`,
hiding an outer type.

`honki/check/expr.honk` calls `type_as_value` before `upvalue_find`;
`honki/check/names.honk` checks current scopes and then type declarations
without comparing the captured binding. Include declaration-site captures
in type/value precedence, retaining rejection when a type hides the
captured variable.
