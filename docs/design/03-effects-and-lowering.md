# 3. Capabilities and Lowering

## 3.1 Surface syntax

A **capability** declares a named set of members, like a trait: a `fn`
member is a call its handler answers, and an `effect` member is an operation
whose handler takes control. A capability holds no state; a handler may.
Members may carry specification contracts:

```honk
pub capability Suspend {
    effect yield();
}

pub capability Emit<T> {
    effect emit(value: T) -> bool
        requires valid(value)
        ensures result == true;
    fn count() -> i64;
}
```

A function's signature states its unhandled **row** of capabilities after
`/`:

```honk
pub fn step() -> i64 / { Suspend, Emit<i64> } {
    if Emit::emit(42) {
        Suspend::yield();
    }
    Emit::count()
}
```

* `/ {}` is the empty row.
* `pub` functions state their unhandled row explicitly (omitting `/ ...` on
  a `pub fn` means `/ {}`).
* Other functions infer their row from the members and callees they invoke
  and do not handle locally. A call to an overloaded name has the row of the
  overload it resolves to.
* A written row bounds its function: every capability the function uses and
  does not handle appears in it.
* An instance in a row may be marked `excl G` or `excl(nodes) G` when the
  function calls an `excl` member of it (§3.7).
* The implicit `Check` and `Abort` capabilities (§3.3) are always permitted
  and are omitted from written rows.
* A **capability group** names a set of capabilities for rows:
  `capability Os = { Stdio, Fs, Env, Process, Clock, Random };`. A group in
  a row stands for its members; a group may name other groups.

A **handler** implements every member of a capability, either as a named
declaration or inline at a `with` expression. Each `fn` member's body is a
function body: its value is the member's result, and it neither resumes nor
aborts the region, nor returns from a function outside it (`return … from`),
so a call returns unless, as with any call, something it calls aborts
(§3.3). Each `effect` member receives its
parameters followed by the tracked one-shot continuation `k` (`k` may be
omitted when the body never resumes):

```honk
handler Counter(sum: i64&) for Emit<i64> {
    effect emit(value, k) {
        sum += value;
        resume(k, true)
    }
    fn count() { sum }
}

var total = 0;
let res = with Counter(&total) { step() };
```

Inside an `effect` member's body:
* `resume(k, v)` (or `resume(k)` when the operation returns `()`) resumes
  the captured computation with `v` and returns the region's result; in tail
  position it makes the operation tail-resumptive.
* A body that ends with a value `r` without calling `resume` aborts: the
  `with` expression's value is `r`, which has the region's result type, and
  pending `defer` blocks run from the operation site outward. A body without
  `k` always aborts this way; with `k` bound it also requires `abandon(k)`.
* `return r from f` (language §7.9) aborts to the enclosing function `f`
  instead of the region.
* Storing `k` into a collection (such as `Queue<Task<A, R> / E>`) parks
  the one-shot continuation as a `tracked` value.

An `effect` member written `requires termination` (`effect abort(msg: const
u8[:]) requires termination;`) has handlers that take no `k` and always
abort, so a call of it never returns, and code after it is unreachable.
Otherwise each handler chooses whether to resume.

`with g = Arena(&mine) { ... }` names the handler instance it installs, for
types and generic arguments inside the region (§3.7).
