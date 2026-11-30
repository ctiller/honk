# honki misses a read-only call result reaching a write through a branch

Language §9.5 (`docs/design/language/09.5-writability.md`): a call's
reference result is read-only if any return path of its callee gives a
read-only one, and a parameter that specializes to the caller's constness
is then read-only at that call.

```honk
fn get(p: const P&) -> P& { return p; }
fn setx(p: P&) { p.x = 3; }
... setx(if c { get(v) } else { get(v) }) ...
```

honki accepts this program and prints 3, with `get` declared before or
after its caller. `honkc check` rejects it at the write ("cannot assign
through this path", 3:18), as it does for `setx(get(v))`, which honki also
rejects.

Cause: `honki/check/constness.honk` `note_constness` records a call passed
directly as the argument (`g.crod`, judged in `judge_constness` once every
body is checked), and `ro_given` looks inside an `If` only for what is
already known read-only when the call is noted; a call inside a branch of
the argument is never recorded for the deferred judgement.

Fix: record each call reachable as the argument's value (through `if`,
`match` and block tails, as `ro_given` walks them) in `g.crod`.
