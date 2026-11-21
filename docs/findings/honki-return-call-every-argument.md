# honki roots a call's reference result returned directly at every argument

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Return) and §7.8 (Iterative return-root fixpoint) root a call's result
where its callee's returns are, mapped through the call's arguments.
`honki/check/refresult.honk` (`want_ref`) judges `return f(...)` of a
reference result by `owner()` (`honki/check/roots.honk`), which roots a
call at every place argument, while `let q: T& = f(...); return q;` is
rooted by the callee's return summary (`call_root`). With
`struct Node { v: i64 }` and
`fn rest(c: Node[>..]&, l: Node&) -> Node& { return c[0]; }`, honki
rejects `fn expr(c: Node[>..]&) -> Node& { var mine = Node { v: 7 }; return rest(c, mine); }`
at the return ("returning a reference rooted in mine") and accepts the
same body written `let q: Node& = rest(c, mine); return q;`.

No case pins either verdict: an ok case under `tests/lifetimes/` with
the direct return is needed before honki changes, and rooting the
direct return by the summary (`root()` for a call in `want_ref`) is the
candidate fix.
