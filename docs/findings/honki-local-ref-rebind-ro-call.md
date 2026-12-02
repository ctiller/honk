# honki local reference `.=` rebind skips deferred call constness

Language §9.5 (`docs/design/language/09.5-writability.md`) and §11.1
(`docs/design/language/11.1-modules-and-globals.md`): a reference slot accepts a
read-only reference only when the slot is `const`, an unannotated variable
inherits `const` from a read-only initializer, and top-level declarations are
order-independent.

In `honki/check/rebind_slots.honk`, `check_rebind` (unlike `rebind_slot` for
fields and elements) calls `note_store` only when `sk.wright && sk.right == 4`,
and tests `!sk.ro && ro_part(...) >= 0` before callees checked after `main` are
in `g.ro_ret`:

1. `var r .= v; r .= get(c); r.x = 3;` with `c: const P` and
   `fn get(p: const P&) -> P& { return p; }` is accepted by `honki` and mutates
   `c` (printing `3`), whereas `honkc check` rejects `r .= get(c)`.
2. `var r .= get(v); r .= c;` with `c: const P` is rejected by `honki`
   ("storing a read-only reference of type const P& in a slot of type P&")
   because `sk.ro` is still false while `main` is checked, whereas `honkc check`
   accepts it.

Fix: call `note_store` in `check_rebind` whenever `!sk.ro`, and defer `check_rebind`'s
read-only store rejection on unannotated `rcall`-initialized locals to
`honki/check/constness.honk` (`judge_constness`) once `g.ro_ret` has converged.
