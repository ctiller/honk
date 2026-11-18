# honki roots a returned reference call result at a by-value scalar argument

`honki/check/roots.honk`'s `owner` roots a call's reference result at the
owner of every argument that is a place, whatever its type, and
`check_return_root` judges a returned call through it. So honki rejects
(at 3:47, "returning a reference rooted in n, which dies with this
function"), where language §9.2 (Return: `a`'s result is rooted where `x`
is, a caller-supplied root) accepts, and honk0 and honkc accept:

```honk
struct Cell { v: i64 }
fn a(x: const Cell&, n: i64) -> const Cell& { return x; }
fn c(x: const Cell&, n: i64) -> const Cell& { return a(x, n); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { let m = Cell { v: 1 }; print(f"{c(m, 1).v}"); }
import os;
```

`return a(x, 1)` is accepted; `let k = 1; return a(x, k);` is rejected
("rooted in k"). Fix: root a call's reference result in `owner` as
`honki/check/retroots.honk`'s `call_roots` does (the callee's summary),
or at least skip arguments that hold no view and lend no storage; add the
program above as an ok case.
