# `honki` `const for` local float adaptation and upvalue source lists

`docs/design/language/06.5-for.md` (§6.5) and `03.1-scalars.md` (§3.1) treat
local named constants in `const for` identically to global named constants.

Two localized gaps remain in `honki/check/constfor.honk`:

1. **Float binder adaptation (`check_binder`):**
   `let A = 2.5; const for<C> in [A] { let x: f32 = C; }` is rejected
   (`expected a value of type f32, got f64`) because `check_binder` ignores
   `fadapt` for local float `const for` binders.
2. **Upvalue local constants (`constant`):**
   `let A = 2.5 * 4.0; fn inner() { const for<C> in [A] { ... } }` is rejected
   (`const for source requires a scalar or string constant`) because `constant`
   only checks `lookup`, not `upvalue_find`.

Fix: honor `fadapt` in `check_binder` for local float binders and resolve
captured local constants via `upvalue_find` in `constant` (and `named_const`),
and add acceptance cases for both.
