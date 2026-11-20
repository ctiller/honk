# A local alias or enum cannot resolve its enclosing type parameter

`docs/design/language/03.2-structs.md` permits block-local `struct`,
`enum` and `type` declarations to reference an enclosing function's type
parameters:

```honk
import os;
fn f<T>(x: T) -> T { type A = T; let y: A = x; y }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{f<i64>(400)}");
}
```

`honki run` rejects line 2, column 31 with `unknown type: T`, instead of
printing `400`; a block-local `enum E { A { v: T }, B }` in `f<T>` is
rejected the same way at its `T`. `honki/check/decls.honk` resolves
non-generic aliases and lays out non-generic enums without their enclosing
function's instantiated environment. Block-local structs, generic or
not, are kept as generic over the parameters they name too
(`honki/check/localtypes.honk`); aliases and enums need the same, their
cached results kept apart across instantiations.

`tests/typing/local_alias_identity_different_enclosing_ok.honk` and
`tests/typing/local_enum_identity_same_ok.honk` now pin these lookups;
the alias also must retain its substituted target's identity across
different enclosing type arguments.
