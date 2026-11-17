# Reference checker ignores the abortfree property

`docs/design/04-proofs-and-lean-kernel.md` §4.1 forbids runtime-check
evidence in an `abortfree` function and requires its callees to be
abortfree. `honki/check/collectfn.honk` instead sets its checking flag only
for the old `checkfree` spelling, while accepting `abortfree` without it.
`honki/check/checkfree.honk` also recognizes the old spelling.

With the reference parser build errors repaired, `honki check` exits 0
on all four reviewed rejections:

* `tests/proofs/runtime_check_checkfree_reject.honk`
* `tests/proofs/ensures_runtime_check_checkfree_reject.honk`
* `tests/errors_tc/checkfree_callee.honk`
* `tests/errors_tc/checkfree_block.honk`

The reference checker must enforce the current property. A spelling-only
repair is insufficient: it also rejects the valid `get_with_requires`
function in `tests/optimizer/proof_based_optimizations.honk` because the
bounds analysis does not use its `requires 0 <= i && i < s.len`.
The repair must retain the required automation floor as well as reject
forbidden evidence; it must not weaken that positive case's oracle.
