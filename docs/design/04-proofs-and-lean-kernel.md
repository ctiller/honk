# 4. Proofs and the Lean Kernel

## 4.1 Surface proof language

Proof and demand code uses Honk syntax and types, and is ghost (erased before
code emission):

* **`spec fn`**: pure, effect-free mathematical functions for specifications;
  may be bodiless (`spec fn valid(d: const Doc&) -> bool;`) in a demand and
  defined elsewhere in the namespace. `reveal f;` and `hide f;` control whether
  `f`'s body is unfolded by automation.
* **`proof` declarations**: static theorems and demands
  (`proof [name]<T>(params) [requires P;] body [decreases D;] [by { ... }];`),
  checked for termination and exported into ambient facts:
  * Parameters may carry refinements (`n: i64 where n >= 0`); multi-parameter
    hypotheses use `requires`.
  * `body` is a boolean expression or `{ stmt*; bool_expr }` block.
  * Executable `fn`s may be called in `proof` bodies and contracts with their
    `honki` semantics (targets §5.1) (`proof(x: Doc) parse(write(x)) ==
    canonicalize(x);`). No capability may escape (`/ {}`): capabilities are
    handled with `with`, and calls owe obligations to terminate without an
    unhandled `Check` (`with Check { ... }` may catch one).
* **Contracts and obligations**:
  * `requires P` and `ensures Q` on functions and capability members (`result`
    names the return value in `ensures`; `old(e)` evaluates `e` at entry),
    `invariant P` on loops (language §6.4), and `decreases D` on loops and
    recursion (language §6.4, §7.8).
  * A `Check` operation (`index`, `range`, `capacity`, `overflow`, `divide`,
    `convert`, language §9.3), a call's `requires` (at the call), a function's
    `ensures` (at each return), an `assert`, a loop `invariant`, a `decreases`
    (language §6.4, §7.8), a refinement binding/assignment/cast, and a
    `tracked` discharge are obligations taking evidence from `unimplemented <
    unverified < sorry < checked < fuzz < proven` (§4.4). An obligation with no
    written `by` clause that built-in automation (§4.2, language §10.5) proves
    is discharged at tier `proven`, emitting no runtime check; otherwise it is a
    compile error unless given a `by` clause (`by { ... }` for `proven`,
    `by { fuzz(); }` for `fuzz`, `by { runtime_check(); }` for `checked`, or
    `by { sorry("..."); }` for `sorry`). None is checked at run time without
    `runtime_check()`. Under `--admit` (`honk0`, stages §6.1, §6.2), one with
    no `by` is assumed/checked at run time. An assumed obligation (`sorry`,
    `fuzz`, or `--admit`) without a runtime check is a proof hole: compiled
    code owes nothing past it where false (targets §5.3).
  * A `requires` takes its evidence at each call (`f(x) by { ... }`), a
    function's `ensures` in its trailing `by` block, and a member's `ensures`
    at each `resume` (effects §3.1): a `by` on `requires` or `ensures` is a
    compile error (language §14.1). In a `proof` declaration, a call with no
    `by` of its own takes the declaration's evidence.
* **Partial types, `spec` fields, and type `invariant`s**:
  * `struct` declarations may declare ghost `spec` fields (`spec model: T`),
    type `invariant P;` clauses, and trailing `..` (`struct Name { ..., .. }`,
    or `struct Name;` for `{ .. }`) completed by the concrete `struct` in the
    same namespace. `enum` declarations may also carry `invariant P;` clauses.
  * Type `invariant`s hold at every construction and field mutation site.
    Multi-assignment (`x.a, x.b = ...;`) and block proofs (`{ ... } by { ... }`)
    defer the check and allow ghost updates until the end of the assignment or
    `by` block.
* **Quantifiers**: `forall x: T, y: U, P` and `exists x: T, P` are boolean spec
  expressions (in `spec fn`s, contracts, and proofs), whose body `P` extends as
  far as it can. A `by` block proves an `exists` goal with `use e;`, leaving `P`
  to prove with `e` for the bound name; outside `by` blocks `use` is an
  identifier (language §14.1).
* **Proof statements and blocks**:
  * `assert P;`, `assert P by { ... };`, and
    `calc { a == b by { ... }; <= c by { ... }; }`. `assert` is only a
    statement (language §14.1); a run-time assertion is
    `assert P by { runtime_check(); };`. `assert o` for an optional `o` means
    `assert o != null` (language §3.8). Flow typing narrows after `assert` as
    after `if P` (language §3.8), whatever its evidence, adding no check.
  * `fuzz()` and `fuzz(gen)` / `fuzz(gen, inv)` in `by { ... }` discharge an
    obligation by property testing; `sorry("prose reason")` assumes one, with a
    warning (tools §7.2).
  * `runtime_check()` in `by { ... }` discharges a decidable obligation by
    evaluating it at run time where it arises, a false one performing its
    `Check` (`Check::contract` for contracts/asserts/refinements, language
    §9.3). One on an obligation with a quantifier (`forall` or `exists`,
    bounded or not) or on a `calc` step is a compile error.
* **Expression and out-of-line function proofs (`by { ... }`)**:
  * `e by { ... }` evaluates `e` once at run time, keeping its type, value, and
    lifetime, and discharges `e`'s obligations with `{ ... }`.
  * `fn name(params) -> Ret by { ... }` (or a trailing `by { ... }` after a
    body) attaches an out-of-line proof block (with parameters, `old(...)`, and
    `result` in scope) to `fn name` as the evidence of each `ensures`:
    `{ ... } by { runtime_check(); }` checks every one on return. `return by { ... }`
    attaches one to a bare `return`.
* **Refinement types (`T where P(it)`)**:
  subtype of `T` carrying predicate `P(it)`, including index refinements
  `i64 in a` (`0 <= it && it < a.len`) and `i64 upto a` (`0 <= it && it <= a.len`).
* **Spec types**: spec code's `int`, `nat`, and `real` are in §4.6.
* **Linear `tracked` types**:
  `tracked struct` and `tracked enum` declare move-only values (exec or ghost).
  One may end its scope unmoved only where its type's (or active variant's)
  `discharge requires P(it);` holds (proved, or assumed in admit mode); one
  with no such clause must be moved. Storage ownership and tracked values obey
  the same resource-flow rules (language §9.8) across parameters, results,
  aggregates, and control-flow paths. Admission does not permit duplication or
  use after move.
* **Whole-function and evidence properties (`verified(p, q)`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's checked
  form `Fn` (targets §5.1), plus built-in properties:
  * `proven`: requires every obligation to have tier `proven` (forbidding
    `fuzz`, `runtime_check()`, and `sorry`), written on a declaration or at
    file top (`verified(proven);`).
  * `checkfree`: requires every obligation in the function and its callees (a
    function, capability member, or block literal judged on its own body;
    builtins and `extern fn`s are checkfree) to have tier `>= fuzz` (`fuzz` or
    `proven`, forbidding `checked` / `runtime_check()`, `sorry`, and lower
    tiers), so no runtime `Check` is emitted.
  * `abortfree`: no run in `honki` ends in an unhandled `Check` or `Abort`
    (targets §5.2).
  * `total`: empty row, `abortfree`, and termination (targets §5.2).
