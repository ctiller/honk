# honki rejects read-only storage as an `if` branch at a `C&?` parameter that only reads

`honki/check/kwblock.honk` (`opt_branches`) judges a storage branch at an
optional reference destination by the slot rule (`ro_store`) at parameters
too. With `struct C { k: i64 }`, `fn gr(r: C&?) -> i64 { if r { return
r.k; } return 0; }` and `let t: const C[2]`, `honki run` accepts `gr(t[0])`
but rejects `gr(if c { t[0] } else { null })` at `t[0]`, "storing a
read-only reference of type const C& in a slot of type C?", as it does
`fn h(s: const C[:]) -> i64 { return gr(if s.len > 0 { s[0] } else { null }); }`.
For `fn gr(r: C&)` it accepts `gr(if c { t[0] } else { t[1] })`.
Language §4.1 (`docs/design/language/04.1-values-and-passing.md`) binds
each branch as the destination binds storage; §9.5
(`docs/design/language/09.5-writability.md`) specializes a parameter to
the caller's constness. `docs/findings/honki-optional-branch-binding-uncovered.md`
lists this rejection as a verdict to pin.

Fix: judge a branch at a parameter as that parameter's argument (with
`docs/findings/honki-optional-parameter-read-only-argument.md`), then a
case each for a read-only use (ok) and a write (reject).
