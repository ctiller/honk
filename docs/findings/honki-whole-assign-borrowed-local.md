# honki misses a whole assignment of a local while a reference to it lives

`docs/design/language/05.1-grow-only-arrays.md` (§5.1) lists whole
assignment `a = ...` among a grow-only array's shrinks, and its rule 4
says: "A live reference to the whole array is a borrow of it, and
conflicts with the shrink unless the shrink is made through it (§9.6)".
`docs/design/language/09.6-borrow-rights.md` puts "whole assignment of a
value holding one" under `excl`.

`honki check` accepts this on main and on this branch, and `honki run`
prints `x1` (so does `honkc run`):

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var G: u8[>..] = [];
    let r .= G;
    G = f"x{args.len}";
    print(f"{r}");
}
import os;
```

With `G.clear();` in place of the assignment, honki rejects: "cannot
clear G while r is still used: it borrows it whole (§5.1)". At a whole
assignment the borrow `r` is not judged (`honki/check/shrinks.honk`'s
`find_holders` skips it: "a borrow of it, not a holder").

Fix: judge a whole assignment against a live reference to the whole
array as a shrink is judged (§5.1 rule 4). The program needs a reject
case under `tests/errors_tc/` as the fix's revert artifact; acceptance
cases are not added in this push, so the case must exist first.
