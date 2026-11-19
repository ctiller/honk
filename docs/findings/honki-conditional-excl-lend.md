# honki rejects most conditional excl lends to an excl parameter

`docs/design/language/05.1-grow-only-arrays.md` (shrinks across calls,
"Inexact roots"): "an `excl` borrow whose root is inexact (`if c { excl a
} else { excl b }`, ...) is an excl use of every candidate local and
caller parameter pointee of matching type", and "Arguments of one call"
judges each candidate against the other arguments.

honki (`honki/check/condlend.honk` `cond_lend_ok`) accepts such an
argument only for a direct argument of a call of a top-level function
with no trailing block and a scalar or no result, made in a top-level
function, whose parameter's target holds no reference or slice, each
candidate a local's or parameter's, the callee storing nothing of one
parameter into another and linking none by a lifetime label. Every other form is still rejected
("lending ... to an excl parameter needs excl"): the same choice written
`match k { 1 => excl a, _ => excl b }`; a target holding views (`fn
put(xs: excl Box[>..]&, s: const u8[:])`); a reference result; a call in
a nested function or block, or of one; a callee storing `out = xs[..]`.
Each needs the stores, result
roots and nested-body summaries of an `excl x` lend made per candidate.

No case pins the accepts: with `fn one(xs: excl i64[>..]&)`, `let r .=
b[0]; print(f"{r}"); one(if c { excl a } else { excl b });` is valid
(`r` is dead at the call) and honki accepts it. Needs an ok case.
