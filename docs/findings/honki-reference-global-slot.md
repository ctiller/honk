# honki rejects a reference global naming a constant

`docs/design/language/03.8-references.md` §3.8: destinations of a
reference type bind lvalues by reference without `&`. `honki`
(`honki/check/globals.honk` `check_globals`, which now lets a `T?` global
name storage) still checks a `T&` global's initializer as a value:

```honk
let A: i64 = 5;
let G: const i64& = A;
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{G}"); }
import os;
```

is rejected with "expected a value of type const i64&, got i64" (2:21),
while `let G = &A;` runs and prints `5`; honk0 prints `5` for both.

Fix: bind a reference global to the place its initializer names, as a
reference local is, judged by `ro_store` (a writable `i64&` naming `A`
stays an error, §9.5, §11.1); add an ok case.
