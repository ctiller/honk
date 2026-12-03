# `honki` multi-value assignment `x, y = f(...)` skips optional narrowing and read-only store checks

`honki/check/tuples.honk` (`check_assign_tuple`) checks only `writable` and `widens` on each target of `x, y = f(...)`, omitting both the un-narrowed optional `=` check (`docs/design/language/03.8-references.md`, enforced for single assignments in `honki/check/rebind.honk`) and `ro_store` / `note_store` / `check_store_root` (`docs/design/language/09.5-writability.md`, `docs/design/language/09.2-roots-and-depth-check.md`).

Observed on `honki`:

* With `fn get_opt_pair(p: const P&) -> P?, i64 { return p, 1; }`, `let c: const P = P { x: 1 }; var v = P { x: 2 }; var o: P? = v; var n = 0; o, n = get_opt_pair(c); if o != null { o.x = 999; }`, `honki check` exits 0 and `honki run` prints `999 1` (mutating `c`); `honk0 check` rejects `o, n = ...`.
* With `fn id_slice_pair(s: u8[:]) -> u8[:], i64 { return s, 1; }`, `s, n = id_slice_pair("A"); s[0] = 66;` on writable `var s: u8[:]`, `honki check` exits 0 and `honki run` mutates `"A"` to `"B"`; `honk0 check` rejects storing `const u8[:]` into `u8[:]`.

Fix: reject un-narrowed optional targets on `=` in `check_assign_tuple`, and enforce per-slot read-only and root store checks.
