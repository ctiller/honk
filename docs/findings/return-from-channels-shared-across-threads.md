# x64 `return … from` channels are shared between threads

`docs/design/language/07.9-return-from.md` ("Unwinding") passes a
`return … from` through "a hidden return discriminant", and
`docs/design/language/13-c-representation.md` makes it thread-local in C.
honkc's machine-code path does not. be/lower declares the discriminant
`gs_rf`, the scalar result channels `gs_lret<spec>_<k>` and the aggregate
channels `gs_lagg`/`gs_ltop` as plain data objects
(`honkc/be/lower/nlr.honk`, rf_data, chan_data and chan16, around lines
32-58). L2 has no thread-local data, so every worker thread shares them.
cg's C output declares them `GS_TLS` and is not affected.

Evidence (main 8db7b8a63): three workers each run 3,000,000 times
`outer(v)`, where a nested recursive `leave(v, d)` does
`return v from outer` from depth `v % 3`, and each worker counts results
that are not `v`:

```
fn outer(k: i64) -> i64 {
    fn leave(v: i64, d: i64) -> i64 {
        if d == 0 { return v from outer; }
        return leave(v, d - 1) + 1;
    }
    let r = leave(k, k % 3);
    return r - 1000000000;
}
```

`--backend x64` reports 229267, 460568 and 384220 bad results. C and
`--backend ir` (whose host runs threads one at a time) report 0. No
acceptance case runs `return … from` in two threads at once. This program,
under tests/threads/ with `0 bad` for each worker, would be one.

Fix: per-thread storage for these objects, reached through a per-thread
block pointer passed explicitly: a hidden argument, or a register pinned by
the program entry, the worker thunk and the trampolines. A spec's data-stack
`sp` cannot find it: a callee's sp is its caller's plus that caller's stack
count (`honkc/be/lower/rz.honk`, callee_sp), so the distance from the tops
base grows along the call path. honkc/le/EFFECTS.md §3.2 plans this block.

Interim (be/x64, this landing): x86-64 makes these objects initial-exec
thread-local (`.tbss`, fs-relative, R_X86_64_TPOFF32); the explicit block
stays the portable design.
