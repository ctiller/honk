# honki rejects read-only optional `if` branch passed to non-mutating `T&?` parameter

`docs/design/language/09.5-writability.md` ("Parameters and returns") specifies
that a parameter declared `T&` (and `T&?`, §3.8) specializes to the caller's
constness, rejecting only when the callee mutates a read-only argument; "Slots"
lists fields, elements, globals, annotated variables, and assignment targets,
not function parameters.

In `honki/check/kwblock.honk:511` (`opt_branches`), `ro_store(g, a, src, x, want)`
is called unconditionally for every optional destination `want`, including a
function parameter. As a result, with `let t: const C[2]` and
`fn gr(r: C&?) -> i64 { if r { return r.k; } return 0; }`, `honki check`
rejects `gr(if c { t[0] } else { null })` with "storing a read-only reference
of type const C& in a slot of type C?", even though `gr(t[0])` and
`gr(if c { &t[0] } else { null })` are accepted.

Fix: distinguish parameter destinations from slot destinations in
`honki/check/kwblock.honk` (`opt_branches`) so a read-only branch passed to a
non-mutating `T&?` parameter specializes to `const` per §9.5, and add an `ok`
acceptance test under `tests/lifetimes/`.
