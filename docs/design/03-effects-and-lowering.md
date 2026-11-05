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
* `pub` functions and entry points state their unhandled effect row
  explicitly (omitting `/ ...` on a `pub fn` means `/ {}`).
* Non-`pub` functions infer their effect row from the operations and
  callees they invoke and do not handle locally.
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
* Ending the operation body with a value `r` without calling `resume`
  aborts the region with value `r` (requiring `abandon(k)` if `k` is
  bound, which runs pending `defer` blocks from the operation site outward).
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
