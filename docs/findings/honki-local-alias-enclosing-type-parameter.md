# A local alias cannot resolve its enclosing type parameter

`docs/design/language/03.2-structs.md` permits a block-local alias to
reference an enclosing function's type parameters:

```honk
import os;
fn f<T>(x: T) -> T { type A = T; let y: A = x; y }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{f<i64>(400)}");
}
```

Interpreters built from `3b0235e7` and `5af794c0` both reject line 2,
column 31 with `unknown type: T`, instead of printing `400`.
`honki/check/decls.honk` eagerly resolves nongeneric aliases without
their enclosing function's instantiated environment. Resolve block-local
aliases in that environment and keep their cached results separate across
instantiations.
