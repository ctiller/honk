# 4. Proofs and the Lean Kernel

## 4.1 Surface proof language

Proof code uses standard Honk syntax and types and is ghost (erased before
code emission):

* **`spec fn`**: pure, effect-free mathematical functions used in
  specifications. `reveal f;` and `hide f;` control whether a `spec fn`'s
  body is unfolded by default automation.
* **`proof fn`**: lemmas checked for termination, taking `requires`
  hypotheses and establishing `ensures` conclusions.
* **Contracts**:
  * `requires P` and `ensures Q` on functions and effect operations
    (`result` names the return value in `ensures`; `old(e)` evaluates `e`
    at entry).
  * `invariant P` and `decreases D` on loops and recursive functions.
  * In verified functions (`verified(...) fn`), contracts are static proof
    obligations. In unverified functions, decidable contracts are checked
    at run time via `Check::contract`, while undecidable contracts are
    static obligations closed by proof or `sorry`.
* **Proof statements and blocks**:
  * `assert P;` and `assert P by { ... };`
  * Calculational proofs: `calc { a == b by { ... }; <= c by { ... }; }`
  * `sorry("prose reason")` assumes an obligation and records the
    assumption in the build output.
* **Expression proofs (`e by { ... }`)**:
  evaluates `e` once at run time with `e`'s type, value, and lifetime,
  while using the ghost block `{ ... }` to discharge static obligations
  arising at sites in `e` (bounds, overflow, division, call
  preconditions, or static shrink/aliasing obligations).
* **Refinement types (`T where P(it)`)**:
  subtype of `T` carrying predicate `P(it)`, including index refinements
  `i64 in a` (`0 <= it && it < a.len`) and `i64 upto a`
  (`0 <= it && it <= a.len`).
* **Linear `tracked` types**:
  `tracked struct` and `tracked enum` declare move-only values (exec or
  ghost) that cannot be implicitly dropped at scope exit and may carry a
  consumption obligation `discharge requires P(it);`. One-shot
  continuations `k: Task<A, R> / E` are `tracked`.
* **Whole-function properties (`verified(p, q) fn`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's
  post-rewrite ghost model `Fn`:
  * `checkfree`: no bounds `Check` (`index`, `range`, `capacity`) remains
    in `Fn`, and every callee is itself `verified(checkfree)`, a builtin, or
    an `extern fn`. Arithmetic checks and `assert` may remain.
  * `abortfree`: no unhandled `Check` operation remains in `Fn`.
  * `total`: empty effect row, `abortfree`, and termination.

## 4.2 Proof automation

`honkc` includes built-in proof-producing automation written in Honk:

1. **Simplification and congruence closure**: term normalization, `spec fn`
   unfolding (`reveal`), and equality propagation with proof generation.
2. **Linear integer arithmetic (`omega`)**: Presburger / linear inequality
   decision over unbounded `int` and fixed-width integers, emitting kernel
   proof certificates.
3. **Bit-vector decision (`bv_decide`)**: certified bit-blasting and
   reflection for fixed-width integer and bitwise obligations.
4. **Case splitting and induction**: structural tactics in `by { ... }`
   and `proof fn`.

## 4.3 DAG-shared proof artifact and Lean kernel checkers

* **DAG-shared proof artifact**: `honkc` exports verified declarations and
  proof obligations in a self-contained, DAG-shared Lean 4 kernel proof
  format.
* **Kernel checkers**:
  1. `crates/lean-kernel` (Rust): standalone reference checker for the
     DAG-shared kernel proof artifact (`Level`, `Expr`, `Declaration`,
     universe constraints, WHNF, definitional equality, inductive types,
     and quotient reduction).
  2. `honkc` kernel checker (Honk): the same Lean kernel checker written
     in Honk and compiled into `honkc`.
  * Both checkers verify the proof artifacts emitted at the self-hosted
    fixed point.
