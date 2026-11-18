# honki accepts a held-field shrink whose holder was forwarded from a parameter

`honki/check/postuse.honk` (`judge_held`) rejects a shrink of a reference
parameter's field while another field may view it only when some call
passes a local holder whose records name that storage, or the function
stores such a view. Language §9.5 read-back rule 3
(`docs/design/language/09.5-writability.md`) gives a field read back from
a reference parameter the parameter's root, inexact, keeping the caller's
precision only when the argument "names an unaliased local holder". Here
`step`'s only caller passes its own parameter, so `w.start` may view
`w.path` and the clear conflicts with its later read (§9.6), yet
`honki check` accepts it:

```honk
struct Pos { x: i64 }
struct Walk { start: const Pos[:], path: Pos[>..] }
fn step(w: excl Walk&) { w.path.clear(); print(f"{w.start.len}"); }
fn mid(w: excl Walk&) { step(excl w); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: [], path: [] };
    w.path.push(Pos { x: 1 });
    w.start = w.path[..];
    mid(excl w);
}
import os;
```

Calling `step(excl w)` from `main` directly is rejected. Fix: without
caller precision, read the field's root as rule 3 gives it; add the case.
