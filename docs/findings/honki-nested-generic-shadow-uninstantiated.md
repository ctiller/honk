# honki misses a nested generic parameter shadowing an uninstantiated generic's

`docs/design/language/11.1-modules-and-globals.md` §11.1: "A generic
parameter ... may not share a name with one around it", which
`tests/errors/generic_shadows_generic.honk` rejects at phase "parse".
`honki/check/pdefaults.honk` (`check_default_names`) compares a nested
function's generic parameters with `g.tenv`, which holds the enclosing
generic's parameters only while an instance is checked, so a generic
never instantiated is not judged.

Evidence: honki accepts and runs (printing `hi`)

```honk
import os;
fn outer<T>(x: T) -> T {
    fn inner<T>(z: T) -> T { z }
    inner(x)
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("hi"); }
```

while it rejects, in the same uninstantiated position, a duplicate block
type ("name already declared in this block: S") and `fn inner<U, U>`
("duplicate type parameter name: U"); honk0 and honkc reject this
program at 4:14 with "generic parameter T shadows a type-level name
around it".

Fix: judge the rule from the enclosing declarations' generic lists, as
the duplicate rules are judged, and add this program as a rejection case.
