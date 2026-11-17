# Variant fields lose const value qualification

`docs/design/language/03.2-structs.md` makes aliases transparent, and
`docs/design/language/09.5-writability.md` forbids modifying const value
fields. `honki/check/decls.honk` records variant fields without their const
qualification:

```honk
import os;
struct Cell { n: i32 }
type A = const Cell;
enum E { V { v: A } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var x: E.V = E.V { v: Cell { n: 17 } };
    x.v.n++;
    print(f"{x.v.n}");
}
```

Interpreters built from `35b8ed5c` and `40871dcb` both print `18` and exit
0; `honk0` rejects the increment. The same happens with `enum E<T> { V {
v: T } }` instantiated with `const Cell`. Preserve value qualification when
recording variant fields, as for struct fields.
