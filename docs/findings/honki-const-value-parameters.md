# Const value parameters lose their writability restriction

`docs/design/language/09.5-writability.md` forbids modifying the fields or
elements of a `const T` value. Both `94350de2` and `a541c8b4` accept this
program and print `5` with exit 0:

```honk
import os;
struct Cell { n: i32 }
fn bump(v: const Cell) -> i32 { fn inc() { v.n += 2; } inc(); v.n }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{bump(Cell { n: 3 })}");
}
```

Independent checks also accept captured element writes through
`v: const i32[2]`, and captured field writes through const value parameters
of named handlers and capability members. `honk0 check` rejects all four.

`honki/check/call.honk` and `honki/check/effects.honk` preserve parameter
binding mutability but do not set `Scope.cval` from value parameter type
annotations. Preserve those annotations' constness when binding parameters,
as `honki/check/stmt.honk` does for locals, and test direct and captured
writes alongside whole reassignment of `var` const values.
