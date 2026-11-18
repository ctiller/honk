# honki compares a self-relative member by its temporary copy's address

`docs/design/language/04.5-equality-and-comparison.md` compares a
reference stored in a struct by the address it names.
`honki/run/equality.honk` (`place_of`) resolves a self-relative link from
the cell it is read at, but `==` in `honki/run/eval.honk` evaluates both
operands onto the value stack, so a link written by `self` names a place
in that temporary copy:

```honk
import os;
struct K { v: i64, me: K&<u16> }
fn same<T>(x: T[:], y: T[:]) -> bool { x == y }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let r1 = K { v: 1, me: self };
    var ks: K[>..] = [];
    ks.push(K { v: 1, me: self });
    print(f"{r1 == r1} {ks[0] == ks[0]} {same(ks[0..1], ks[0..1])}");
}
```

honki built from `7160f77b` prints `false false true` and exits 0; each
operand's link names the operand itself, so the spec gives
`true true true`. Resolve a self-relative link against the storage the
operand was read from, or leave such operands undefined.
