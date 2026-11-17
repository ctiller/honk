# Const value qualification disappears inside array element types

`docs/design/language/03.2-structs.md` makes aliases transparent, and
`docs/design/language/09.5-writability.md` forbids modifying const value
fields. `honki/check/decls.honk` resolves aliases inside array element
types without preserving their const value qualification:

```honk
import os;
struct Cell { n: i32 }
type Frozen = const Cell;
fn f() -> i32 {
    var x: Frozen[2] = [Cell { n: 11 }, Cell { n: 12 }];
    x[0].n = 22;
    return x[0].n;
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f()}"); }
```

Reference interpreters built from `35b8ed5c` and `8ec32717` both print
`22` and exit 0; `honk0` rejects the mutation. The same loss occurs for
`T[2]` in a function instantiated with `T = const Cell`. Preserve element
qualification through alias expansion and generic substitution, and use it
when checking mutations of element paths.
