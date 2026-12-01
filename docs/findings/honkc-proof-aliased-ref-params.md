# honkc proves a requires that an aliased reference parameter falsified

honkc (origin/main 27523cdbd, and with the call-returned-reference fix)
accepts this program; built, it exits 77, so `g` ran with `n == 100000`:

```honk
fn g(n: i64) -> i64
    requires 0 <= n && n < 8192
{
    if n >= 8192 { return 77; }
    return 1;
}
fn two(p: i64&, q: i64&) -> i64 {
    q = 5;
    p = 100000;
    return g(q);
}
program main(args: const u8[:][:]) -> i64 / { } {
    var x = 5;
    return two(x, x);
}
```

The type checker accepts `two(x, x)` (two `i64&` lends of one variable).
When `two` is checked on its own, the prover treats `p` and `q` as
distinct storage: the write `p = 100000` keeps `q == 5`
(`honkc/proof/proof_exec.honk`, Assign; `exact_write_place`,
`honkc/proof/proof_place_values.honk`).

One of the two is wrong, and the spec decides which:
- if §9.6 (`docs/design/language/09.6-borrow-rights.md`) forbids two
  mutable lends of one place in one call, `two(x, x)` must be rejected by
  the type checker and the prover's assumption stands;
- if it allows them, a write through one reference parameter must forget
  every other reference parameter of a type it can alias, and the program
  above must be a "failed to prove requires" reject.

Found by the adversarial review of the call-returned-reference fix
(probe p13).
