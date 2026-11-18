# An abortfree ok case's functions can overflow

`tests/proofs/checkfree_copy_bytes_of_keep_facts_ok.honk` expects `ok` for
three `verified(abortfree)` functions returning `a[i] + c`, `a[i] + b.len`
and `v[i] + c.len` on `i64`. Each sum overflows when the element is near
`i64.max`, a `Check::overflow` (`docs/design/language/06.2-integer-semantics.md`)
that `verified(abortfree)` forbids
(`docs/design/04-proofs-and-lean-kernel.md` §4.1). With
`a = [1, 9223372036854775807]`, `g(a, 1)` ends in an unhandled overflow
under both `honki run` and `honkc run`; `honki check` accepts only because
overflow is unjudged (`docs/findings/honki-abortfree-unjudged-checks.md`).

Fix: keep the index reads but make the result unable to overflow (return
`a[i]` and use `c` / `b.len` in a comparison, or sum into `u64`).
