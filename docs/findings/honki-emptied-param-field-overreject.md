# honki rejects an emptied field of an excl parameter after a statement that cannot store into it

`honki/check/heldfield.honk` (`emptied`, `store_call`) keeps a reference
parameter's field holding its callers' view unless every statement between
the emptying and the shrink is an assignment or a declaration naming
nothing of the holder, and any call of a nested function counts as a
store. Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`,
emptied holders) voids the exemption only for "an untracked store or a
call that may store into it", a nested function only if it "captures the
holder or the array". `honki check` rejects this (main's honki accepts):

```honk
struct Walk { start: const u8[:], path: u8[>..] }
fn step(w: excl Walk&) {
    w.start = "";
    let k = w.start.len;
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

with `cannot clear w.path while w.start is still used`; likewise with
`let k = z();` for a nested `fn z() -> i64 { return 3; }`, or only that
declaration, or `print(f"{w.path.len}");` in place of the `let`. The same
statements before a local holder's shrink are accepted. Fix: void the
exemption only by a store or a call §5.1 names; add these as ok cases.
