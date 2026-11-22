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

A bare member call of a generic capability (`Emit::emit(42)` for `Emit<T>`)
treats the instantiations the enclosing `with`s install or the function's
written row names as an overload set, ranked by the arguments as in language
§7.1 — including §8.2 tag dispatch across distinct variant instantiations
(`Echo<Packet.A>`, `Echo<Packet.B>` for `p: Packet`); a tie between distinct
instantiations (`Emit::count()` when both `Emit<bool>` and `Emit<i64>` are in
scope) is an ambiguity compile error, disambiguated by writing the capability's
type arguments (`Emit<i64>::count()`); with no candidate in scope, `T` is
inferred from the arguments (language §7.7).

* `/ {}` is the empty row.
* `pub` functions state their unhandled row explicitly (omitting `/ ...` on
  a `pub fn` means `/ {}`).
* Other functions infer their row from the members and callees they invoke
  and do not handle locally. A call to an overloaded name has the row of the
  overload it resolves to.
* A written row bounds its function: every capability the function uses and
  does not handle appears in it.
* A capability in a row may be marked `excl G` or
  `excl(entries) G` when the function calls an `excl` member of it (§3.7),
  for a member `entries` that no index type names.
* The implicit `Check` and `Abort` capabilities (§3.3), and the implicit
  capability of `return … from` (language §7.9), are always permitted and are
  omitted by default from written rows (naming `Check` or `Abort` explicitly in
  a written row is allowed and redundant).
* A **capability group** names a set of capabilities for rows:
  `capability Os = { Stdio, Fs, Env, Process, Clock, Random };`. A group in
  a row stands for its members; a group may name other groups.

A **handler** implements every member of a capability and no other, either as
a named declaration or inline at a `with` expression. Each `fn` member's body is a
function body: its value is the member's result, and it neither resumes nor
unwinds the region, nor returns from a function outside it (`return … from`),
so a call returns unless, as with any call, something it calls unwinds
(§3.3). Each `effect` member's body is a **control body**: it receives the
member's parameters, and every path through it ends in one of four exits:

* `resume e` (or bare `resume` when the member returns `()`) ends the body
  and returns `e` from the operation to its call site, which continues the
  region. `resume` is a jump, like `return`: nothing in the body runs after
  it.
* `unwind e` (or bare `unwind` when the region's result is `()`) ends the
  body and the region: the `with` expression's value is `e`, which has the
  region's result type, and pending `defer` blocks run from the operation
  site outward.
* `become f(args)` ends the body and hands the operation to the call: if the
  call returns `v`, the operation resumes with `v` (so the call's result type
  is the member's); if it unwinds, the unwinding passes through this region.
  The body's `defer` blocks run before the call. `become` takes any call: a
  member of another capability (`become Abort::abort(msg)`, delegation) or a
  function (`become fallback(x)`); it is also a tail call in function bodies
  (language §7.12).
* `return r from f` unwinds to the innermost invocation of `f` active outside
  this handler's `with` (§3.4, language §7.9).

Falling off the end of a control body is a compile error, except on a path
that completion inference (language §7.3) shows does not continue, such as a
call of `exit`, `native_stack_overflow_abort`, or a function/member whose
`ensures` constant-evaluates to `false` (`abort`). A plain `return` and a bare `guard c;` are compile errors
in a control body. `resume` and `unwind` belong to the nearest control body:
they cannot appear in a nested function, block literal, or `defer` inside it.
In a named handler or a capability's default (§3.6), `unwind e` is checked
against the result type of each region the handler is installed at, and the
handler specializes per installation (language §10.2).

A handler member may restate its member's generics, parameter types, result
types, and contracts; what it writes must match the capability's exactly,
rights included (language §9.6).

```honk
handler Counter(sum: i64&) for Emit<i64> {
    effect emit(value) {
        sum += value;
        resume true
    }
    fn count() { sum }
}

var total = 0;
let res = with Counter(total) { step() };
```

A member's `ensures` clauses (proofs §4) state how its handlers may exit:
`ensures P` holds whenever the operation resumes (with `result` naming the
resumed value), so `ensures false` says it never resumes. The prelude's
`Abort` member is declared so, with a result type its call site chooses:

```honk
capability Abort {
    effect abort<T = ()>(msg: const u8[:]) -> T ensures false;
}
```

`abort("no")` therefore types as whatever its position needs (`if c { x }
else { abort("no") }`), and as `()` where nothing constrains it (language
§7.1), and because its `ensures false` constant-evaluates to `false`,
completion inference treats it as non-resuming (language §7.3). Like every
contract, `ensures false` is proved when proofs are checked and assumed, not
checked, in admit mode (proofs §4). A member's `ensures` is a proof obligation
only, never a run-time check (`Check::contract`, language §9.3). A member that
always resumes is a `fn` member.

A member may also be declared with whole-function properties
(`verified(abortfree) fn nodes() -> T[>..]&;`, proofs §4.1). Every handler's
body for that member must have them, as a `verified` function's body must,
and a call of the member counts as a call of a function that has them, so a
`verified(abortfree)` function may call it.
