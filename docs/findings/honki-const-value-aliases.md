# Const value aliases lose writability restrictions

Aliases are transparent in `docs/design/language/03.2-structs.md`, and
`docs/design/language/09.5-writability.md` forbids modifying const value
fields. Reference interpreters built from `562b8f63` and `e17e0372`
nevertheless accept this program and print `18` with exit 0:

```honk
import os;
struct C { n: i32 }
type Frozen = const C;
fn f(var x: Frozen) -> i32 { x.n = 18; x.n }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{f(C { n: 9 })}");
}
```

`honk0 check` rejects the field assignment. In
`honki/check/constness.honk`, `const_typed` only examines the annotation
node's written right; resolving an alias in `honki/check/decls.honk` loses
value constness before parameter binding. Preserve const value
qualification through transparent alias expansion, and cover aliased
parameters alongside direct annotations with writable-copy counterparts.
