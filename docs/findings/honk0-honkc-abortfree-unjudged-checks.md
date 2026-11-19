# honk0 and honkc judge only bounds checks under abortfree

`docs/design/04-proofs-and-lean-kernel.md` §4.1: under `abortfree` "every
obligation in the function and its callees ... has tier `>= fuzz` ... so
no runtime `Check` is emitted, and no unhandled `Abort` escapes";
`docs/design/language/10-compilation-model.md` §10.5 lists the §9.3
checks as `Check::index`, `Check::range`, `Check::capacity`,
`Check::overflow`, `Check::divide`, and `Check::convert`.

honk0 and honkc judge the index and slice checks and (since the abortfree
cluster work) the capacity check of a push or append onto a limited array
and the range check of `pop` and `pop_n`. They accept without complaint:

* `Check::overflow`, `Check::divide` and `Check::convert` obligations;
* an unhandled `Abort`.

Evidence: both `honk0 check` and `honkc check` exit 0 with no diagnostic on

```
import os;
verified(abortfree) fn f(x: i64, y: i64) -> i64 { return x + 1 + 10 / y; }
verified(abortfree) fn g() { abort("x"); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{f(args.len, 1)}");
    if args.len > 5 { g(); }
}
```

`docs/findings/honki-abortfree-unjudged-checks.md` records the same gap in
the reference checker, the open question of the `abort` builtin (§4.1 also
calls every builtin abortfree), and which error a rejection reports when
several obligations are unproved (`tests/errors_tc/checkfree_block.honk`
holds an unproved overflow in `t += a[x]` beside the index check its
oracle names; honk0 and honkc report the index check). No case covers the
unjudged kinds.

Options: as that finding's: judge each §9.3 kind and unhandled `Abort`
with a case for each, settling the `abort` builtin and which error is
reported.
