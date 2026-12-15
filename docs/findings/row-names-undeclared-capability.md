# A row naming no declared capability is accepted

honki and honkc both accept a function whose written row has a plain entry
naming a capability that nothing declares (honki ignores the entry; honkc
does not count a written row entry it finds unused, declared or not; with
`excl Nope` honkc rejects the caller, while honki still runs it):

```honk
import os;
fn gen(k: i64) -> i64 / { Nope } { k }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{gen(1)}"); }
```

honki prints `1`; honkc accepts it. The same holds for `/ { Fuzz }` without
the standard library's `fuzz` module, which `docs/design/04.5-fuzzing.md`
says declares `Fuzz` (and which `stdlib/` does not have yet).

`docs/design/03-effects-and-lowering.md` describes rows as naming
capabilities, capability groups and instantiations of generic ones (and 03.7
generic capability parameters), and language §11.1 says "A name means its
innermost declaration, whatever its kind; using it as another kind ... is an
error". Nothing found says what a row entry that resolves to no declaration
is.

Question: is a row entry naming no declared capability a compile error?
