# 4. Proofs and the Lean Kernel

## 4.1 Surface proof language

Proof and demand code uses standard Honk syntax and types and is ghost (erased
before code emission):

* **`spec fn`**: pure, effect-free mathematical functions used in
  specifications; may be bodiless (`spec fn valid(d: const Doc&) -> bool;`) in
  a demand and defined elsewhere in the namespace. `reveal f;` and `hide f;`
  control whether a `spec fn`'s body is unfolded by default automation.
* **`proof` declarations**: static theorem constants and demands
  (`proof [name]<T>(params) [requires P;] body [decreases D;] [by { ... }];`),
  checked for termination and exported as theorem constants in the namespace's
  ambient fact environment:
  * Parameters may carry refinements (`n: i64 where n >= 0`); multi-parameter
    hypotheses use `requires`.
  * `body` is a boolean expression or `{ stmt*; bool_expr }` block expression
    (supporting multi-step laws over mutating `&` APIs).
  * Executable `fn`s may be called directly inside `proof` bodies and contracts
    via their `ExecFn`/`Fn` operational semantics
    (`proof(x: Doc) parse(write(x)) == canonicalize(x);`). No capability may escape
    (`/ {}`): user/platform capabilities must be handled with `with`, and unhandled
    `Check` operations and divergence become static obligations that the calls
    terminate without triggering `Check` (a `with Check { ... }` handler may
    catch `Check` to specify failure behavior).
* **Contracts**:
  * `requires P` and `ensures Q` on functions and capability members
    (`result` names the return value in `ensures`; `old(e)` evaluates `e`
    at entry), and `invariant P` and `decreases D` on loops and recursion.
  * In `verified(...) fn`, contracts are static proof obligations. In
    unverified functions, decidable contracts run via `Check::contract`, while
    undecidable contracts are closed by proof, `fuzz`, or `sorry`.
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
    `calc { a == b by { ... }; <= c by { ... }; }`.
  * `fuzz()` and `fuzz(gen)` / `fuzz(gen, inv)` in `by { ... }` discharge an
    obligation empirically by property testing; `sorry("prose reason")` assumes
    an obligation and records it in the build output.
* **Expression and out-of-line function proofs (`by { ... }`)**:
  * `e by { ... }` evaluates `e` once at run time with `e`'s type, value, and
    lifetime, while using `{ ... }` to discharge static obligations in `e`.
  * `fn name(params) -> Ret by { ... }` (or a trailing `by { ... }` after a
    function body) attaches an out-of-line proof block (with parameters,
    `old(...)`, and `result` in scope) to `fn name`.
* **Refinement types (`T where P(it)`)**:
  subtype of `T` carrying predicate `P(it)`, including index refinements
  `i64 in a` (`0 <= it && it < a.len`) and `i64 upto a`
  (`0 <= it && it <= a.len`).
* **Linear `tracked` types**:
  `tracked struct` and `tracked enum` declare move-only values (exec or
  ghost) that cannot be implicitly dropped at scope exit and may carry
  `discharge requires P(it);`.
* **Whole-function and evidence properties (`verified(p, q)`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's
  post-rewrite ghost model `Fn`, plus built-in properties:
  * `proven`: requires a Lean-kernel proof (forbidding `fuzz` and `sorry`),
    written on a declaration or at file top (`verified(proven);`).
  * `checkfree`: no bounds `Check` (`index`, `range`, `capacity`) remains
    in `Fn`, and every callee is `verified(checkfree)` (a function or a
    capability member, effects §3.1), a builtin, or
    `extern fn`. Arithmetic checks and `assert` may remain.
  * `abortfree`: no unhandled `Check` or `Abort` operation remains in `Fn`.
  * `total`: empty row, `abortfree`, and termination.
