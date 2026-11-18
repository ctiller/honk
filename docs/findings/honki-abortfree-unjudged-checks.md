# Reference checker judges only bounds checks under abortfree

`docs/design/04-proofs-and-lean-kernel.md` §4.1 makes `verified(abortfree)`
cover every obligation of the function and its callees (tier `>= fuzz`,
forbidding `sorry`) and any unhandled `Abort`, and makes `total` imply
`abortfree`. `honki/check/abortfree.honk` judges only `Check::index`, the
`Check::range` of slices, `pop` and `pop_n`, and the `Check::capacity` of
pushes and appends (a `resize` is undefined); `honki/check/decls.honk`
forbids only `runtime_check`. Accepted unjudged:

* `Check::overflow`, `Check::divide` and `Check::convert` obligations;
* `sorry` evidence;
* a call of `abort` or another unhandled `Abort`;
* a `verified(total)` function's checks, without `abortfree` written.

Evidence: `honki check` exits 0 on
`verified(abortfree) fn f(x: i64) -> i64 { assert x > 0 by { sorry("no"); }; return x + 1; }`
called from `main`. No case covers any of the four.

Oracle question this raises: reviewed rejections such as
`tests/errors_tc/checkfree_callee.honk` (`t += get(i, a)`, `t: i64`) and
`tests/errors_tc/checkfree_block.honk` also hold an unproved
`Check::overflow` before or around the check their oracle names; once
overflow is judged, which error is reported is unspecified.

Fix: judge each `docs/design/language/09.3-runtime-checks.md` kind with the
floor, forbid `sorry`, judge unhandled `Abort`, judge `total` as
`abortfree`, with a case for each; either state which of several errors
a rejection reports or make those cases' accumulators provably bounded.
