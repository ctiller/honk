# Capability member and named handler parameter constness disagree across spec, `honki`, and `honkc`

`honki/check/effects.honk` (`check_perform` and `check_with_handler`) validates arguments to capability members (`Cap::m(...)`) and named handlers (`with H(...)`) via `check_arg` without recording or enforcing writability (`ro_store` / `note_constness`). Consequently `honki` accepts passing a `const` value to an unannotated `T&` parameter of a capability member or named handler and mutating it inside the handler body (`b.x = 999` or rebinding a writable local reference to `b`).

Meanwhile, the specification and `honkc` disagree on whether unannotated `T&` parameters specialize or fix `write`:

* **Capability member parameters:** `docs/design/language/09.7-inferred-and-declared-rights.md` states that a capability member parameter grants "exactly the right written, write when none is: a capability member's handlers' bodies differ, and an `extern fn` has no body to infer from." However, `honkc` specializes capability member `T&` parameters per installed handler body (accepting `Op::run(v, c)` when the handler only reads `b`, and rejecting only when the handler writes or stores `b` into a writable slot).
* **Named handler parameters:** `docs/design/03.7-capability-instances.md` states that a named handler's borrowed parameters are "declared or inferred as a function parameter's is (language §9.7)." However, `honkc` rejects `with H(v, c)` at the `with` site (`storing a read-only reference of type const P& in a slot of type P&`) even when `H`'s members never mutate the parameter.

Questions:

1. Should unannotated `T&` / `T[:]` capability member parameters require writable arguments at `Cap::m(...)` per `docs/design/language/09.7-inferred-and-declared-rights.md`, or specialize per installed handler as `honkc` currently implements?
2. Should named handler `T&` / `T[:]` parameters infer constness from member bodies per `docs/design/03.7-capability-instances.md`, or require explicit `const` at `with H(...)`?
