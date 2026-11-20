# Proposed acceptance cases: `use e;` and evaluated claims

Spec: `docs/design/language/14.1-statements-and-expressions.md`,
`docs/design/04-proofs-and-lean-kernel.md`. No case under `tests/` writes `use e;`, and neither compiler parsed it
(both read `use [1, 0, 1];` as indexing `use`). Both now do (branch
`proof-eval`). Proposed cases, each `program main` so honk0 runs it:

1. `syntax`, ok (language §14.1 `usestmt`, proofs §4.1): a plain `proof`
   proved with `use 5;`, one with `use [1, 2];`, and `use();` for
   `exists u: (), true`. Any compiler accepts a plain proof it cannot
   prove, so this checks parsing only.
2. `syntax`, ok (language §14.1 "elsewhere `use` is an identifier and
   `use(x);` a call"): `fn use(x: i64) -> i64`, called as `use(3);` in a
   body and `let use = 1;` read outside any `by` block.
3. `proofs`, reject, phase proof, message "proof" (proofs §4.1, 04.2):
   `verified(proven) proof p() exists t: u64[], sum(t) == 7 by { use [1, 2]; };`
   No sound compiler proves it, floor or not.
4. `proofs`, reject, message "proof" (proofs §4.1 "calls owe obligations
   to terminate without an unhandled `Check`"): a `verified(proven)`
   claim whose witness makes a called function index out of range.
5. `proofs`, ok, only if the floor gains closed-term evaluation (see
   `docs/findings/proof-eval-beyond-floor.md`): the case 3 claim with `use [3, 4];`,
   and `verified(proven) proof q() fib(20) == 6765;`.

honkc's own checks are `honkc/proof/testdata/run.sh`.
