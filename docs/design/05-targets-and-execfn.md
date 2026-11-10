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

## 5.4 Trusted semantics and proof checking

The trusted model of Honk is written in Honk, in `stdlib/proof/`. It defines
`Fn`'s values, machine states, and small-step transition relation independently
of the compiler's symbolic executor, arithmetic solver, optimizer, and backend.
Those implementations produce evidence about the model; their conclusions do
not define its semantics.

The model gives meaning to storage and aliasing, lexical scope, calls and
returns, control flow, capability handling, and explicit `Check` operations.
Its arithmetic follows the source types, including finite-width bounds,
overflow, truncating division, and Euclidean modulo (language §6.2). A model
fragment outside the checker's supported subset is unverified, never silently
replaced by `true`, zero, or an unconstrained value.

A proof artifact identifies the function model and the obligation it proves.
The checker checks its conclusion against the obligation independently
reconstructed from that model and the declaration's contracts. Every obligation
claimed as `proven` must have a checked proof, and an accepted proof of a
different or weaker proposition does not discharge it. Source preconditions
may be assumptions of a function theorem; callers must establish them. An
arithmetic relation, branch invariant, or callee result invented by automation
must instead be derived from the model or an already checked theorem. It may
not be added as an assumption merely because the solver uses it.

The Lean encoding exports this model and its definitions as well as the
theorems about it. Checking only a solver's generated implications is
insufficient. The trusted base includes the model, its encoding, the proof
checker, and the mechanisms that execute them until those mechanisms are
verified. Proof search and compiler rewrites remain outside that base.

There are separate correspondence obligations: Honk source elaboration to
`ExecFn`; `fn_model` and the Lean encoding to the model's semantics; each
rewrite to preservation of that semantics; and emitted code to the rewritten
model. A checked kernel theorem alone establishes none of these links.
An artifact's source or build digest identifies what was checked but is not a
proof of correspondence. Similarly, a proof that the Honk kernel checker
accepts only derivations valid in a pinned Lean metatheory does not establish
that the compiler modeled its source correctly.
