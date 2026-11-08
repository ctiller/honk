# 5. Executable Model and `lower`

## 5.1 `ExecFn` and `fn_model`

In `honkc` and `stdlib/`:

* **`ExecFn`** is the library-visible executable representation of a
  typechecked, monomorphized, handler-resolved function and the finite
  table of specialized definitions it reaches. Every remaining run-time
  check (`Check::index`, `Check::overflow`, etc.) is an explicit node in
  `ExecFn`.
* **`Fn`** is the deep ghost embedding of `ExecFn` exported as Lean
  inductive types, equipped with a small-step operational semantics in
  `stdlib/proof/`.
* **`spec fn fn_model(f: const ExecFn&) -> Fn`** deterministically
  projects an `ExecFn` value into its ghost counterpart `Fn`.

## 5.2 Verified library rewrites

Compiler optimization and check-elimination passes in `honkc` (including
bounds-check elimination) are library functions from `ExecFn` to `ExecFn`:

* A rewrite states its semantic preservation contract comparing
  `fn_model(input)` and `fn_model(result)` under the obligations proved at
  each eliminated `Check` site.
* Whole-function properties (`verified(abortfree)`, `verified(total)`) are
  checked against `fn_model(output)` of the rewritten `ExecFn` before
  backend emission; `verified(checkfree)` is judged before optimization
  (language §10.5).

## 5.3 Invocable lowering (`lower(p, target)`)

Lowering from `ExecFn` to target bytes is a compile-time operation in
`honkc` for any target backend compiled into the compiler:

```honk
let spirv_bytes: const u8[:] = lower(my_shader_program, Target.SpirV);
```

* A **backend** is a library function `fn(f: const ExecFn&) -> u8[:]` with
  a `requires` clause over `fn_model(f)`.
* Calling `lower(p, target)` specializes `p` against the handlers in scope
  and the target's platform capabilities, runs the verified rewrite passes to
  produce `f: ExecFn`, checks the backend's `requires` obligations over
  `fn_model(f)`, and evaluates the backend to a compile-time `u8[:]`
  constant.
* **Host C99 and `libtcc` JIT** form the built-in baseline backend shared
  by `honk0` and `honkc`. `honk0` omits `lower(p, target)` and emits host
  C99 directly.
