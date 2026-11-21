# honki reports a later shrink before an earlier error in a nested function's body

Tools §7.2 (`docs/design/07.2-diagnostics.md`) reports errors in source
order, the first fixed by acceptance cases. In
`tests/errors_tc/shrink_merged_readback_global.honk`'s shape, with
`struct N { v: i64, next: N&? }`, `struct Box { n: N& }` and nested
`fn put(ns: N[>..]&) { let h = &ns[1]; let bad: i64 = true; G = Box { n:
h }; }` in `main`, followed by `put(NODES); NODES.clear();
print(f"{G.n.v}");`, `honki check` reports the clear ("cannot clear
NODES while G is still used") first, though the type error in `put`
comes earlier. At bb2cd53b6 honki reported the type error first for this
`put`, and the clear first only with `G = Box { n: ns[1] };`.
`honki/check/nestcall.honk` (`call_arg_stores`, with
`honki/check/bodylet.honk`) judges the call before the nested body is
checked. Options: check a nested function's body before judging its
calls' stores, or hold a call-site shrink error until earlier errors in
source order are known. A reject case under `tests/errors_tc/` with both
errors is needed (compare `docs/findings/honki-print-and-first-error-order.md`).
