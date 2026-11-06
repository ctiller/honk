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
  `discharge requires P(it);`. One-shot continuations `k: Task<A, R> / E` are
  `tracked`.
* **Whole-function and evidence properties (`verified(p, q)`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's
  post-rewrite ghost model `Fn`, plus built-in properties:
  * `proven`: requires a Lean-kernel proof (forbidding `fuzz` and `sorry`),
    written on a declaration or at file top (`verified(proven);`).
  * `checkfree`: no bounds `Check` (`index`, `range`, `capacity`) remains
    in `Fn`, and every callee is `verified(checkfree)`, a builtin, or
    `extern fn`. Arithmetic checks and `assert` may remain.
  * `abortfree`: no unhandled `Check` or `Abort` operation remains in `Fn`.
  * `total`: empty row, `abortfree`, and termination.

## 4.2 Proof automation

`honkc` includes built-in proof-producing automation written in Honk:

1. **Simplification and congruence closure**: term normalization, `spec fn`
   unfolding (`reveal`), and equality propagation with proof generation.
2. **Linear integer arithmetic (`omega`)**: Presburger decision over `int` and
   fixed-width integers, emitting kernel proof certificates.
3. **Bit-vector decision (`bv_decide`)**: certified bit-blasting and reflection
   for fixed-width integer and bitwise obligations.
4. **Case splitting and induction**: structural tactics in `by { ... }` and
   `proof` declarations.

## 4.3 DAG-shared proof artifact and Lean kernel checkers

* **DAG-shared proof artifact**: `honkc` exports verified declarations and
  obligations in a self-contained, DAG-shared Lean 4 kernel proof format.
* **Kernel checkers**: `crates/lean-kernel` (Rust) and the self-hosted `honkc`
  kernel checker (Honk) both verify the DAG-shared proof artifact (`Level`,
  `Expr`, `Declaration`, universe constraints, WHNF, definitional equality,
  inductive types, and quotient reduction) at the self-hosted fixed point.

## 4.4 Validation demands and evidence hierarchy

* **Separation and inheritance**: a demand file declares a namespace's
  interface via open structs (`struct Name { ..., .. }` / `struct Name;`),
  bodiless `spec fn`s, bodiless `fn`s, and `proof` declarations. Implementation
  and proof files `import` the demand file and supply concrete structs (which
  must include all demanded fields), `fn`/`spec fn` bodies, and proofs
  (`fn ... by { ... }`, `proof name(...) by { ... }`, and ambient `proof`
  lemmas). An implementation `fn` inherits its demand's `verified(...)`,
  `requires`, and `ensures`; extra contracts on the implementation or `by`
  declaration follow Liskov refinement (weaker `requires` or additive
  `ensures`/`decreases`).
* **Evidence tiers and `fuzz(gen)` retraction**:
  * Tiers order as `unimplemented` < `unverified` < `sorry` < `fuzz` < `proven`.
    Demands accept `fuzz` or `proven` by default and forbid `sorry`;
    `verified(proven)` forbids `fuzz` as well.
  * Default `by { fuzz(); }` filters structural inputs by `requires`/invariants
    and fails if too few valid samples pass. A custom generator
    `by { fuzz(gen); }` (or `fuzz(gen, inv)`) incurs two `verified(proven)`
    demands on `gen`: soundness `proof(s) P(gen(s))` and retraction
    `proof(x) requires P(x) { gen(x) == x }` (or `gen(inv(x)) == x`).
* **Reporting**: `check` on a demand file alone verifies well-typedness and
  reports counts (`proved`, `fuzzed`, `sorry`, `unverified`, `unimplemented`);
  `build` and `run` require all reachable `fn` and `struct` demands to be
  implemented.
