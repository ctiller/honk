# No acceptance case catches a failure in a deeper activation of the handler's own function

`docs/design/03.2-ast-lowering.md` and `docs/design/03.3-check-effect.md`
send a `Check` operation to the handler of the `with` enclosing the failing
call, however deep. When that `with` is in a recursive function and the
failure comes from a deeper activation of the same function, the handler
that runs is the nearest activation's. No case under `tests/` has this
shape, so the suite cannot see a backend that resumes the wrong activation.

The SpirV backend at main 47b4b722d (`honkc/be/spv/func.honk` `_setjmp`,
`honkc/be/spv/intr.honk` `spv_longjmp`) does exactly that, and passed every
suite case it ran:

```
fn f(n: i64) -> i64 {
    if n == 0 { let xs: i64[1] = [1]; let i = n + 5; return xs[i]; }
    with Check {
        effect index(i: i64, len: i64) { return 100 from f; }
        // the other members return -2 from f
    } { return f(n - 1) + 1; }
}
// print(f"{f(1)} {f(3)}")
```

`honki run`, `honkc run` (C) and `--backend x64` print `100 102`;
`honkc run --backend spv` prints `101 103`. The spec text decides the
outcome, so this needs only an acceptance case (for example under
`tests/effects/`, beside `tests/effects/check_handler_callee.honk`), and no
design question.
