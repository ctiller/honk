# `qpoll_zero_padded.honk` passes a non-fixed lvalue to `qput` without `copy`

Language §11.2 (`docs/design/language/11.2-concurrency.md`) specifies that
`qput(v: T) -> bool` obeys §4.1: non-fixed lvalues are never copied implicitly
and require `qput(copy(v))`.

`tests/threads/qpoll_zero_padded.honk` line 27 currently writes `qput(k);`
with variable-class `k: K..` (which `honk0` and `honkc` reject per §4.1,
while `honki` currently accepts). Update line 27 to `qput(copy(k));` (removing
the case from `honk0`/`honkc` baselines), fix `honki` to reject non-fixed
lvalues at `qput`, and add a reject case for `qput(k)`.
