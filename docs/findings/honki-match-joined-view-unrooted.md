# honki loses the roots of a view joined by `match`

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
merged values) gives a value joined from `match` arms the union of their
roots, and §5.1 rule 3 (`docs/design/language/05.1-grow-only-arrays.md`)
rejects this program at `a.clear()`, as honk0 does ("cannot clear a while
s is still used"). `honki run` accepts it and prints the reused storage
(`ZZZ`); the same with `if` in place of `match` is rejected:

```honk
import os;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: u8[>..] = [];
    a.append("abc");
    let s = match a.len { 3 => a[..], _ => "" };
    a.clear();
    a.append("ZZZZZZZZ");
    print(f"{s}");
}
```

A copy of an element of such a slice (`let zs = match k { 3 => q2[..], _ =>
q1[..] }; var w = zs[0];` with `q2`'s element viewing `a`) is missed alike.
Fix: give a `match` value its arms' roots as `if` does in `honki/check/`;
add the program under `tests/errors_tc/`.
