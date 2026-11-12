# 4. Proofs and the Lean Kernel

## 4.1 Surface proof language

Proof and demand code is standard Honk syntax and types, and ghost (erased
before code emission):

* **`spec fn`**: pure, effect-free mathematical functions for specifications;
  may be bodiless (`spec fn valid(d: const Doc&) -> bool;`) in
  a demand and defined elsewhere in the namespace. `reveal f;` and `hide f;`
  control whether a `spec fn`'s body is unfolded by default automation.
* **`proof` declarations**: static theorem constants and demands
  (`proof [name]<T>(params) [requires P;] body [decreases D;] [by { ... }];`),
  checked for termination and exported as theorem constants into the
  namespace's ambient facts:
  * Parameters may carry refinements (`n: i64 where n >= 0`); multi-parameter
    hypotheses use `requires`.
  * `body` is a boolean expression or a `{ stmt*; bool_expr }` block (for
    multi-step laws over mutating `&` APIs).
  * Executable `fn`s may be called directly inside `proof` bodies and contracts
    via their semantics in `honki` (targets §5.1)
    (`proof(x: Doc) parse(write(x)) == canonicalize(x);`). No capability may escape
    (`/ {}`): user/platform capabilities must be handled with `with`, and unhandled
    `Check` operations and divergence become static obligations that the calls
    terminate without triggering `Check` (a `with Check { ... }` may catch
    `Check` to specify failure).
* **Contracts**:
  * `requires P` and `ensures Q` on functions and capability members
    (`result` names the return value in `ensures`; `old(e)` evaluates `e`
    at entry), `invariant P` on loops (language §6.4), and `decreases D` on
    loops and recursion (language §6.4, §7.8).
  * In `verified(...) fn`, contracts and `assert`s are static proof
    obligations. In every function a call's `requires` is an obligation at
    the call, and outside `verified(...)` it, an `assert`, a loop
    `invariant`, and a `decreases` (language §6.4, §7.8) each need evidence
    where written: a proof, `runtime_check()`, `fuzz`, or `sorry` (§4.4).
    None is checked at run time otherwise, and one without evidence is a
    compile error. In unverified functions, a decidable `ensures` runs via
    `Check::contract`, while an undecidable one is closed by proof, `fuzz`,
    or `sorry`.
* **Partial types, `spec` fields, and type `invariant`s**:
  * `struct` declarations may declare ghost `spec` fields (`spec model: T`),
    type `invariant P;` clauses, and trailing `..` (`struct Name { ..., .. }`,
    or `struct Name;` for `{ .. }`) completed by the concrete `struct` in the
    same namespace. `enum` declarations may also carry `invariant P;` clauses.
  * Type `invariant`s hold at every construction and field mutation site.
    Multi-assignment (`x.a, x.b = ...;`) and block proofs (`{ ... } by { ... }`)
    defer the invariant check and allow ghost updates until the end of the
    assignment or `by` block.
* **Quantifiers**: `forall x: T, y: U, P` and `exists x: T, P` are boolean
  spec expressions (in `spec fn`s, contracts, and proofs), whose body `P`
  extends as far as it can. A `by` block proves an `exists` goal with the
  statement `use e;`, which leaves `P` to prove with `e` for the bound name;
  outside a `by` block `use` is an ordinary name (language §14.1).
* **Proof statements and blocks**:
  * `assert P;`, `assert P by { ... };`, and
    `calc { a == b by { ... }; <= c by { ... }; }`. `assert` is only a
    statement (language §14.1); a run-time assertion is
    `assert P by { runtime_check(); };`. Flow typing narrows after an
    `assert` as after `if P` (language §3.8), whatever its evidence.
    Execution continues past it only where `P` holds when its evidence is
    `runtime_check()` or `proven`, or when it narrows: a narrowing never
    removes a check, so one behind `sorry`, `fuzz`, or `--admit` keeps a
    run-time check of `P`, performing `Check::contract` when false.
    Otherwise a `sorry` or `fuzz` assert is assumed.
  * `fuzz()` and `fuzz(gen)` / `fuzz(gen, inv)` in `by { ... }` discharge an
    obligation by property testing; `sorry("prose reason")` assumes
    an obligation and records it in the build output.
  * `runtime_check()` in `by { ... }` discharges a decidable obligation by
    evaluating it at run time where it arises, a false one performing
    `Check::contract` there (language §9.3); one that quantifies over an
    unbounded domain (`forall s: u8[], ...`) is a compile error.
* **Expression and out-of-line function proofs (`by { ... }`)**:
  * `e by { ... }` evaluates `e` once at run time, keeping its type, value,
    and lifetime, and discharges `e`'s static obligations with `{ ... }`.
  * `fn name(params) -> Ret by { ... }` (or a trailing `by { ... }` after a
    function body) attaches an out-of-line proof block (with parameters,
    `old(...)`, and `result` in scope) to `fn name`; `return by { ... }`
    attaches one to a bare `return`.
* **Refinement types (`T where P(it)`)**:
  subtype of `T` carrying predicate `P(it)`, including index refinements
  `i64 in a` (`0 <= it && it < a.len`) and `i64 upto a`
  (`0 <= it && it <= a.len`).
* **Spec types**: spec code's `int`, `nat`, and `real`, and its exact
  arithmetic, are in §4.6.
* **Linear `tracked` types**:
  `tracked struct` and `tracked enum` declare move-only values (exec or
  ghost). One may end its scope unmoved only where its type's (for an enum
  value, its variant's) `discharge requires P(it);` holds (proved, or assumed
  in admit mode); one whose type has no such clause must be moved. Storage
  ownership and tracked values obey the same resource-flow rules (language
  §9.8), including parameters, results, aggregates, and every control-flow
  path. Admission does not permit duplication or use after move.
* **Whole-function and evidence properties (`verified(p, q)`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's
  checked form `Fn` (targets §5.1), plus built-in properties:
  * `proven`: requires a Lean-kernel proof (forbidding `fuzz`,
    `runtime_check()`, and `sorry`),
    written on a declaration or at file top (`verified(proven);`).
  * `checkfree`: no bounds `Check` (`index`, `range`, `capacity`) remains
    after language §10.5's discharges and proofs, and every callee is `verified(checkfree)` (a function or a
    capability member, effects §3.1), a builtin, or
    `extern fn`. Arithmetic and `Check::contract` checks may remain.
  * `abortfree`: no run of the function in `honki` ends in an unhandled
    `Check` or an `Abort` (targets §5.2).
  * `total`: empty row, `abortfree`, and termination (targets §5.2).
