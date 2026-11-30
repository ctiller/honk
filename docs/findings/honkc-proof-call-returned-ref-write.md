# honkc proves a requires that a write through a call-returned reference falsified

honkc (origin/main 7ab57f7cc) accepts, and runs to exit 77, this
program, whose call `g(x)` has `x == 100000`:

```honk
fn g(n: i64) -> i64
    requires 0 <= n && n < 8192
{
    if n >= 8192 { return 77; }
    return 1;
}
fn pick(p: i64&) -> i64& { return p; }
program main(args: const u8[:][:]) -> i64 / { } {
    var x = 5;
    let r .= pick(x);
    r = 100000;
    return g(x);
}
```

`bind_ref_target` (`honkc/proof/proof_refs.honk`) gives a reference bound
to a call's result the target -2 (unknown), and the `Assign` case of
`honkc/proof/proof_exec.honk` then havocs only `r`: `x` keeps the value 5,
and the requires is "proven". The same holds for `setr(pick(x))` with
`fn setr(p: i64&) { p = 100000; }`.

A second form: `let re, rk .= both(x, y);` (`fn both(p: i64&, q: i64&)
-> i64&, i64& { return q, p; }`), then `if rk >= 0 && rk < 8192 { x =
100000; return g(rk); }` is accepted and exits 77: the VarDecl case gives
names after the first a fresh atom with no reference target, so a write
to the referent never reaches them.

Proofs §4.1 (`docs/design/04-proofs-and-lean-kernel.md`) and §9.6
(`docs/design/language/09.6-borrow-rights.md`) need `requires` to hold at
the call; a write through a reference whose target is unknown must
forget every variable the producing call could have returned a reference
to (each argument passed as `T&`). Each program above should be a reject case.
