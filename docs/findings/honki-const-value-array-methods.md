# Const value arrays permit growth and shrink

`docs/design/language/09.5-writability.md` forbids modifying const value
elements, while whole-variable reassignment follows binding mutability.
Reference interpreters built from `562b8f63` and `e17e0372` nevertheless
accept this program and print `3` with exit 0:

```honk
import os;
fn f(var x: const i32[..4]) -> i64 { x.push(12); x.len }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{f([1, 2])}");
}
```

Replacing `x.push(12)` with `x.resize(0)` is also accepted and prints `0`.
`honk0 check` rejects both methods as non-writable uses.

`honki/check/array.honk` invokes `writable` with `W_SET` for array methods;
`honki/check/places.honk` then applies `cval_whole`'s reassignment exception
even when `g.wmethod` names a growth or shrink. Restrict that exception to
whole-value reassignment and cover const array method rejection alongside
valid whole reassignment.
