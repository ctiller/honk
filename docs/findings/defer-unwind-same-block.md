# Whether an unwind out of a deferred statement runs its block's other ones

`docs/design/language/06.6-defer.md` runs a block's deferred statements
"when its declaring block terminates by any ... unwinding exit", newest
first, and lets calls in a body unwind (rule 2). It does not say what
happens to the block's older deferred statements, not yet run, when a
`return ... from` in a call made by a newer one leaves the block:

```honk
fn f() -> i64 {
    fn h() { return 0 from f; }
    { defer { y = 1; } defer { h(); } }
    5
}
```

`honki/run/effects.honk`'s `run_defers` drops them ("ends the block with
it"): `y = 1` does not run. If they ran, a `let y` assigned after `f()`
would be assigned twice; if they do not, a `var y` read after `f()` is
unassigned. `honki/check/dflow.honk` takes either as possible, so both
programs are rejected.

Candidates: the remaining deferred statements of the block run (as for
any exit of it), or they are dropped (as honki runs it).
