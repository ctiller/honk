# A relative link through a var reference a loop rebinds: verdicts no case pins

`honki/check/loopnull.honk` (`var_link_rejudge`) judges a relative link
made in a loop from a `var` reference declared before it again at the
loop's end, against the roots the body left the reference, unless every
path from the loop's head to the link rebinds it (`rebound_to`); another
parameter's pointee there becomes a requirement on each call, as
`rel_root`'s (language §9.2, §3.9). Only
`tests/errors_tc/rebind_root_identity.honk` pins it. With `var n: Node&
= poolA[1];` before a `for` whose body ends `poolA[0].next .= n; n .=
poolB[0];` (`next: Node&<u32>?`), honki now rejects, where main
accepted, when the body begins with nothing, an `if` rebinding `n` with
no or an empty `else` (or in `{ }`), a `match` arm not rebinding it, a
`for` or `while` that does, or a `block`/`loop` that may `break` before
its `.=`; and the rebinding in an inner loop after the link, in a
`while`, with reference parameters, and a literal's link. In
`fn f(pool: Node[>..]&, x: Node&)` with `n .= x;` instead,
`f(poolA, poolB[0])` (directly, through a caller, recursively, or as a
function value) and a local in place of `x` are rejected. Each needs a
reject case; `f(poolA, poolA[0])` an ok case.

honki accepts, as main, a body whose every path to the link rebinds `n`
(`n .= poolA[0];` as a statement, in `{ }`, in each branch, or in a
`block`/`loop` before its `break`), and `poolA[0].next .= n; if i == 1
{ n .= poolB[0]; break; }`, while `...; n .= poolB[0]; break;` is
rejected; honkc rejects the statement form and both `break` forms. Whether `n`, rebound across roots
at one depth, is then inexact is the open point of
`honki-relative-rebound-reference-exact.md`; this finding takes no side.
Loops calling a nested function, function value, block literal or
capability member, or holding a `with`, are not judged this way.
