# `honki` skips parameter-vs-local scope-depth check on `.=` rebinding

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
"Rebinding and loops") permits rebinding a `var` reference with `.=`
only within the same root or to a root at the same scope depth, where a
parameter's root carries the call site's scope depth (strictly shallower
than any local of the callee).

In `honki/check/rebind.honk` (`depth_rebind`, lines 708-726), the check
returns early when `s.rdepth < 1 || rr.depth < 1`, so `var n: Node& =
pool[1]; n .= loc;` inside `fn f(pool: Node[>..]&) { var loc = ...; }`
is accepted by `honki check` even though `honk0 check` rejects `n .=
loc;` under §9.2.

Fix: check parameter-vs-local scope-depth mismatch in `depth_rebind` and
add a §9.2 rejection case under `tests/errors_tc/`.
