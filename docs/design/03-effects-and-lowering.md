# 3. Effects and Lowering

## 3.1 Surface syntax

An **effect** declares a named set of operations, optionally carrying
specification contracts:

```honk
pub effect Suspend {
    fn yield();
}

pub effect Emit<T> {
    fn emit(value: T) -> bool
        requires valid(value)
        ensures result == true;
}
```

A function's signature states its unhandled effect row after `/`:

```honk
pub fn step() -> i64 / { Suspend, Emit<i64> } {
    if Emit::emit(42) {
        Suspend::yield();
    }
    1
}
```

* `/ {}` is the empty effect row.
* `pub` functions state their unhandled effect row explicitly (omitting
  `/ ...` on a `pub fn` means `/ {}`).
* Other functions infer their effect row from the operations and callees
  they invoke and do not handle locally.
* A written row bounds its function: every effect the function performs
  and does not handle appears in it.
* The implicit `Check` effect is always permitted and is omitted from
  written effect rows.

A **handler** implements every operation of an effect, either as a named
declaration or inline at a `with` expression. Each operation receives its
parameters followed by the tracked one-shot continuation `k` (`k` may be
omitted when the body is tail-resumptive or aborting):

```honk
handler Counter(count: i64&) for Emit<i64> {
    fn emit(value, k) {
        count += value;
        resume(k, true)
    }
}

var total = 0;
let res = with Counter(&total) { step() };

let res2 = with Emit<i64> {
    fn emit(value, k) {
        total += value;
        resume(k, true)
    }
} {
    step()
};
```

Inside an operation body:
* `resume(k, v)` (or `resume(k)` when the operation returns `()`) resumes
  the captured computation with `v` and returns the region's result.
* Without `k`, the body is tail-resumptive: its final value is the
  operation's result (`fn get() { current }`).
* `return r from f` (language §7.9) aborts: control leaves the region for
  the enclosing function `f`, running pending `defer` blocks from the
  operation site outward.
* With `k` bound, ending the body with a value `r` without calling
  `resume` aborts the region with `r` and requires `abandon(k)`.
* Storing `k` into a collection (such as `Queue<Task<A, R> / E>`) parks
  the one-shot continuation as a `tracked` value.

## 3.2 AST-to-AST lowering

After name resolution, typechecking, and monomorphic specialization, each
effect operation call `E::op(args...)` is bound statically to its
enclosing `with` handler instance and lowered AST-to-AST into core
constructs before optimization, bounds-check elimination, and code
generation:

1. **Tail-resumptive operations (`resume(k, expr)` in tail position)**:
   the handler operation body lowers to a nested function in the `with`
   block's scope capturing the handler's parameters as free variables, and
   `E::op(args...)` lowers to a direct call to that nested function.
2. **Aborting operations (exiting without calling `resume`)**:
   the `with` region is wrapped in a synthetic named function scope
   `__region_target`, and exiting the handler body with value `r` lowers
   to `return r from __region_target;`, unwinding intermediate frames,
   running pending `defer` blocks, and restoring data-stack watermarks.
3. **Suspending operations (`k` is stored, passed, or resumed non-tail)**:
   each function in the call chain between the `with` boundary and the
   suspending operation lowers to a state-machine frame struct
   (`__Frame_f`: state tag, parameters, locals live across suspension
   points, and inline frame structs of suspending callees) and a step
   function `__step_f(frame: __Frame_f&) -> __StepResult<R>`. The
   one-shot continuation `k: Task<A, R> / E` is the `tracked` top-level
   frame struct of compile-time fixed size.

## 3.3 The `Check` effect

Run-time checks perform operations on the prelude's `Check` effect:
`index`, `range`, `capacity`, `overflow`, `divide`, `convert`, `stack`,
and `contract`. The default handler formats the failure and exits with status
70. Any `Check` operation whose precondition is proved by bounds-check
elimination or an explicit proof block is omitted before code generation.

## 3.4 Handler scope

* An operation inside a handler's operation body is handled outside the
  `with` that installed that handler, never by the handler itself, so a
  handler may wrap the enclosing handler of the same effect.
* An operation performed by a function value (language §7.6), a block
  literal or a named function passed as an argument, is handled where the
  value is passed: it joins the row of the function containing the
  argument, and handlers the receiving function installs do not handle it.

## 3.5 Platform effects and `Foreign`

Everything a program exchanges with the world outside it passes through
the **platform effects**, which the standard library's `os` module
declares, so that a handler can stand in for the platform: replay recorded
results, inject failures, or record what happened.

| Effect | Covers |
|---|---|
| `Stdio` | standard input, output, and error; the `print` builtin |
| `Fs` | files and directories |
| `Env` | arguments, environment variables, the resource directory |
| `Process` | child processes |
| `Clock` | wall and monotonic time, sleeping |
| `Random` | entropy from the platform |
| `Net` | sockets |
| `Thread` | workers and typed queues (language §11.2) |

Calling an `extern fn` (language §7.10) performs **`Foreign`**, an effect
with no operations that no `with` handles; only entry points (§3.6)
discharge it. A function whose row lacks `Foreign` therefore reaches native
code only through handlers its callers install. An `extern fn` that writes
a row performs that row instead: the declaration is a trusted assumption,
as `sorry` is in a proof (`extern fn sqrt(x: f64) -> f64 / {};`).

`exit` and `abort` end the program and perform no effect.

## 3.6 Entry points and default handlers

`main` and every worker (language §11.2) are **entry points**. An entry
point's row, written or inferred, holds only platform effects and
`Foreign`.

```honk
default handler NativeClock for Clock {
    fn now_ns() { os_time_ns() }
}
```

* A `default handler` takes no parameters. The compiler installs it for
  its effect around each entry point whose row contains that effect.
* A program has at most one default handler per effect; `os` declares one
  for each platform effect.
* A default handler's operations perform only `Foreign` and `Check`.
* Each running worker has its own default handlers; no handler is shared
  between threads.

