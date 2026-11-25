# `honki` does not root reference fields read out of a call result

`docs/design/language/09.2-roots-and-depth-check.md` (§9.2) specifies that a
reference field read out of a call's result (`callee(args...).r`) has an
inexact root uniting the roots of every compatible reference or slice argument
(direct or reachable inside an argument's fields or elements) and any
static/global roots (§9.5 read-back).

Evidence: `honki/check/postuse.honk` (`grown_param`) does not follow locals
bound to `id(v).r`, keeping `tests/errors_tc/holder_param_callee_grow.honk`
failing in `tests/baseline/honki.txt`.

Fix: implement §9.2's type-based argument-union rooting for `callee(args...).r`
in `honki`, remove `holder_param_callee_grow.honk` from `honki.txt`, and add
ok/reject cases for `pick`-like callees.