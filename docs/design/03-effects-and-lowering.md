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
  they invoke and do not handle locally. A call to an overloaded name
  performs the row of the overload it resolves to.
* A written row bounds its function: every effect the function performs
  and does not handle appears in it.
* The implicit `Check` and `Abort` effects (§3.3) are always permitted and
  are omitted from written effect rows.
* An **effect group** names a set of effects for rows:
  `effect Os = { Stdio, Fs, Env, Process, Clock, Random };`. A group in a row
  stands for its members; a group may name other groups.

A **handler** implements every operation of an effect, either as a named
declaration or inline at a `with` expression. Each operation receives its
parameters followed by the tracked one-shot continuation `k` (`k` may be
omitted when the body never resumes):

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
  the captured computation with `v` and returns the region's result; in tail
  position it makes the operation tail-resumptive (`fn get(k) { resume(k,
  current) }`).
* A body that ends with a value `r` without calling `resume` aborts: the
  `with` expression's value is `r`, which has the region's result type, and
  pending `defer` blocks run from the operation site outward. A body without
  `k` always aborts this way; with `k` bound it also requires `abandon(k)`.
* `return r from f` (language §7.9) aborts to the enclosing function `f`
  instead of the region.
* Storing `k` into a collection (such as `Queue<Task<A, R> / E>`) parks
  the one-shot continuation as a `tracked` value.

An operation may fix what its handlers do; unmarked, it is each handler's
choice:
* `requires resumption` (`fn get() -> T requires resumption;`): every
  handler body binds `k` and resumes it exactly once on every path, so a
  call of the operation always returns to its caller.
* `requires termination` (`fn abort(msg: const u8[:]) requires
  termination;`): handler bodies take no `k` and always abort, so a call of
  the operation never returns, and code after it is unreachable.
