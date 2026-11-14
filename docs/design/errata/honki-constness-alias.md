# honki misses a write through a local rebinding of a T& parameter

A read-only argument for a `T&` parameter is an error wherever the callee
writes through it (language §9.5), but `honki` sees only writes rooted at
the parameter itself: `fn setx(p: P&) { let r .= p; r.x = 3; }` called as
`setx(q)` from `fn f(q: const P&)` runs and prints 3, where `honk0` and
`honkc` reject it at 3:30. Fix: follow the parameter's local rebindings.
