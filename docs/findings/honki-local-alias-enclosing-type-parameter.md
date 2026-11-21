# A local alias cannot resolve its enclosing type parameter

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
printing `400`. `honki/check/decls.honk` resolves non-generic aliases
without their enclosing function's instantiated environment. Block-local
structs and enums are kept as generic over their enclosing functions'
generic parameters (`honki/check/localtypes.honk`); aliases need the same,
their cached results kept apart across instantiations.

`tests/typing/local_alias_identity_different_enclosing_ok.honk` pins this
lookup; the alias also must retain its substituted target's identity
across different enclosing type arguments.
