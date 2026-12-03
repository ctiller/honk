# `honki` ignores inline `with` handler member bodies during `return ... from` extent and constness walks

`honki/check/extent.honk` (`extent_walk` and `propagate_from_walk`) walks `kids(a, e, c)` and `callee_of(g, a, e)`, which do not traverse inline `with` handler member bodies or `Cap::m(...)` calls (`docs/design/language/07.9-return-from.md`, `docs/design/language/09.5-writability.md`; distinct from `docs/findings/honki-member-callee-return-from.md`).

Observed on `honki`:

* `capability Op { fn go(); }`, `fn helper() { return 42 from target; }`, `fn target() -> i64 { 0 }`, and `main` running `with Op { fn go() { helper(); } } { Op::go(); }` with no enclosing `target()` call: `honki check` exits 0 and `honki run` exits 3 (`honki: stuck`); `honk0 check` rejects (`no enclosing call of target`).
* With `let G_CONST: const P = P { x: 1 };`, `fn helper_ro() { return G_CONST from get_opt_ovl; }`, `fn get_opt_ovl(x: i64) -> P? { null }`, and `fn get_opt_ovl() -> P? { with Op { fn go() { helper_ro(); } } { Op::go(); } null }`, `honki check` fails to mark `get_opt_ovl()` read-only (exits 0) and `o.x = 999` mutates `G_CONST` to `999` in `honki run`; `honk0 check` rejects (`cannot assign through this path`).

Fix: walk reachable handler member bodies in `honki/check/extent.honk`, scoping active targets outside the `with` per §7.9.
