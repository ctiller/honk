# `honki run` recurses infinitely on a non-place fixed-array call branch joined as a slice

`docs/design/language/06.4-control-expressions.md` (§6.4 rule 7) and
`03.10-slices.md` (§3.10) join fixed-array branches as slices.

In `honki/run/eval.honk:150-154`, a `Block` branch propagates `g.nconv` to
its tail, but a non-place `TK.Array` branch that is not a `Block` — such as
`show(match x { 0 => make_name(), _ => "none" })` where
`fn make_name() -> u8[5]` — still passes `honki check` and hits infinite
recursion / OOM in `honki run` (`eval -> place -> temp -> eval`).

Fix: handle non-place `TK.Array` values converted to `TK.Slice` by evaluating
with `eval_node` into a temporary slot without re-entering `eval`'s slice
conversion, and add an acceptance case.
