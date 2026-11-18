# Whether a call passed a const reference to an emptied holder voids the emptying

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, emptied
holders) voids an emptying for "a call passed a reference or matching
reference-holding value to the holder's storage", with no writability
qualifier. `honki` (main and this change alike) decides it three ways for a
call `rd` that only reads:

```honk
struct Walk { start: const u8[:], path: u8[>..] }
fn rd(w: const Walk&) -> i64 { return w.path.len; }
fn step(w: excl Walk&) {
    w.start = "";
    let k = rd(w);
    w.path.clear();
    print(f"{w.start.len} {k}");
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: "", path: [] };
    w.path.push('a');
    w.start = w.path[..];
    step(excl w);
}
import os;
```

is rejected (`cannot clear w.path while w.start is still used`); the same
statements on a local `w` in `main` are accepted (prints `0 1`), as is
`step` passing `rd` a `struct H { wr: const Walk& }` value holding `w`.

Open: whether a const reference (or a value holding only const
references) is a call that "may store into" the holder. Either way, add the
param, local and held forms as cases with one oracle.
