# Proof-Based Optimization Ideas

One of the primary design goals of Honk's proof system is to allow the compiler to perform aggressive optimizations whenever a property is known to hold—whether proved statically (`by { ... }`, `verified(proven)`), checked at call boundaries (`runtime_check()`), or assumed under `--admit`.

As stated in [03.3-check-effect.md](design/03.3-check-effect.md) and [05.3-compiled-code-and-lower.md](design/05.3-compiled-code-and-lower.md):
> *"A pass may remove a run-time `Check` where an obligation, whatever its evidence, shows it cannot fire (effects §3.3), a function's own `requires` included: a false assumed one is a hole, and a false checked one stops the run first."*

This document catalogs the compiler's proof-erasure boundary, first-pass optimizations, and longer-range "wild" optimization opportunities enabled by the proof system.

---

## 1. Bridging the Proof System into `optimize`, `bce`, and `codegen`

Historically, `erase_proofs` ran immediately after parsing and stripped almost all proof constructs before `typecheck`, `optimize`, `bce`, and `codegen` executed, leaving only statement-level `assert(P)` lowered to `\x1fassume(P)` (`BuiltinKind::Assume`).

### 1.1 Function Preconditions (`requires(P)`)
- **Mechanism**: Every decidable `requires(P)` on an executable function is lowered to an entry `\x1fassume(P)` statement (or prepend to the function's entry block without disturbing the original proof-pass AST node IDs).
- **Impact**:
  - `bce` immediately knows all linear difference-bound and interval facts from the function's preconditions (e.g., `pos + 16 <= src.len`, `n > 0`, `idx < table.len`).
  - When `optimize` inlines a small function, its `\x1fassume(P)` statements are inlined into the caller, propagating callee preconditions into the caller's basic block if not already known.

### 1.2 Loop Invariants (`invariant(P)`)
- **Mechanism**: Decidable loop `invariant(P)` clauses at the head of `while`, `loop`, and `for` bodies that are not already rewritten into runtime checks are lowered into `\x1fassume(P)` at the start of the loop body.
- **Impact**:
  - In `bce`, `walk_while`, `walk_loop_expr`, and `walk_for_loop` call `strip_kills(body)` to invalidate difference-bound constraints on any variable mutated in the loop.
  - With `\x1fassume(P)` at the top of `body`, `bce` immediately re-establishes the loop invariant at the start of every iteration *after* `strip_kills(body)`. Complex non-unit-step loops (`while bit_count < 15`, cursor-advancing loops in parsers/codecs, binary searches) retain full bounds and range facts inside the loop body.

### 1.3 Refinement Types (`T where P`) & Casts (`e as (T where P)`)
- **Mechanism**:
  - For function parameters `x: T where P`, substitute `it := x` (or the refinement binder) into `P` and inject `\x1fassume(P[x])` at function entry.
  - For local bindings `let x: T where P = init` and casts `e as (T where P)`, inject `\x1fassume(P)` so downstream uses of `x` inherit the refinement predicate in `bce`.
  - For return types `-> (T where P)`, treat `P[result]` as an implicit `ensures(P[result])`.

### 1.4 Call-Site Postconditions (`ensures(Q)`)
- **Mechanism**:
  - Preserve decidable `ensures(Q)` clauses across erasure (or summarize their interval/relational bounds on `result` and mutated arguments).
  - When `bce` walks a call `let y = f(a, b)`, instantiate `Q[result := y, params := args]` (when arguments are side-effect-free places/variables and `Q` does not depend on `old(...)`) and feed `cond_facts` into the caller's domain.
- **Impact**: Callers learn exact return-value ranges (e.g., `ensures(result >= 0 && result <= n)`) across non-inlined calls and recursion.

### 1.5 Struct & Enum Type Invariants (`invariant(P)`)
- **Mechanism**:
  - When a `struct S` declares decidable `invariant(P)` (e.g., `invariant(pos >= 0 && pos <= buf.len)`), any function accepting `s: S` or `s: S&` can assume `P[s]` at entry and after any call that takes `s` by reference.
  - When an `enum E` declares an invariant or refined payload, `match` on `E` can assume the payload invariant in the corresponding arm.

---

## 2. Expanding Runtime Check Elimination (`nobc` / `nonneg`)

Even with existing BCE facts (and especially once `requires` and `invariant` feed BCE), several runtime checks in C codegen can be eliminated whenever `bce` proves the operation cannot fault:

### 2.1 Narrowing Integer Casts (`x as u8`, `x as u16`, `x as u32`, `x as i32`)
- `Bce::cast_term` already computes whether the source expression's proven `[lo, hi]` interval fits within the target integer type's `[tlo, thi]`.
- By marking the `AsCast` node with `nobc = true` when `cast_term` succeeds and skipping `GS_RANGE` / `GS_RANGE_U` in `cast_int`, proven narrowing casts compile to zero-cost C casts (`(uint8_t)x`), matching `as!` without needing unsafe syntax.

### 2.2 Bit Shifts (`x << k`, `x >> k`)
- `<<` and signed `>>` emit calls to `gs_shl_{sfx}(l, r)` and `gs_shr_{sfx}(l, r)` to check shift count bounds (`0 <= r < bits`) and signed left-shift overflow.
- When `bce` proves `0 <= r < bits` (and for signed `l << r`, that `l` is non-negative and `l <= (MAX >> r)`), setting `nobc = true` on the binary node emits raw C `<<` and `>>`.

### 2.3 Unary Negation (`-x`)
- Signed `-x` calls `gs_neg_{sfx}(x)` to guard against `x == INT_MIN`.
- When `bce` proves `x > INT_MIN` (i.e. `lo > type_min`), setting `nobc = true` emits raw `-(x)`.

### 2.4 Array & Slice Builtin Checks (`pop(n)`, `resize(n)`, Limited-Array `T[<=N]` Capacity)
- **`pop(n)` (`BuiltinKind::PopN`)**: When `bce` proves `0 <= n <= a.len`, set `nobc = true` on the call node and skip `if ((uint64_t)nn > (uint64_t)ol) gs_abort(GS_E_POPN)`.
- **Limited-array capacity (`T[<=N]`)**: `bce` already tracks `Place::cap` for `T[<=N]`. When `a.len + delta <= cap` is proven for `push`, `append`, or `resize`, set `nobc = true` and elide `GS_E_CAPACITY`.

---

## 3. Control-Flow, Representation, and Backend Optimizations ("Wild" Optimizations)

### 3.1 Proof-Driven Dead-Branch Pruning & Condition Folding
- When a pure boolean condition `cond` in `if cond`, `while cond`, `&&`, or `||` is already entailed (`query(cond)` holds) or refuted (`query(!cond)` holds) by the active BCE/proof domain:
  - Fold `cond` to `true` or `false`.
  - When a callee with internal defensive checks (`if pos >= src.len { return Err(...); }`) is inlined into a loop whose `invariant(pos + 16 <= src.len)` is proven, the defensive branch folds away completely.

### 3.2 Exhaustive `match` Pruning & Unchecked Tag Dispatch
- For integer `match` expressions, any arm whose range `[lo, hi]` is disjoint from the scrutinee's proven `[slo, shi]` interval is dead and can be removed.
- If the remaining arms partition `[slo, shi]`, the final arm needs no comparison and the trailing `gs_abort(GS_E_UNREACHABLE)` is eliminated.
- For enums where an invariant or refinement proves which variant is active (e.g. `Result.Ok` after `is_ok()`), `match` collapses to a direct field projection with no tag branch.

### 3.3 Emitting C Compiler Assumptions (`GS_ASSUME`)
- Lowering `\x1fassume(cond)` on pure scalar expressions to a C macro `GS_ASSUME(cond)`:
  - Clang: `__builtin_assume(cond)`
  - GCC: `do { if (!(cond)) __builtin_unreachable(); } while (0)`
  - MSVC: `__assume(cond)`
- Exposes Honk's verified preconditions, loop invariants, and assertions directly to the C compiler's middle-end (LLVM/GCC/MSVC), enabling:
  - Auto-vectorization (SIMD) without scalar remainder loops when lengths are proven multiples of 4/8/16.
  - Elimination of redundant comparisons and sign-extensions in generated C.
  - Better register allocation and loop unrolling from bounded trip counts.

### 3.4 Scalar Struct-Field Tracking in BCE
- Currently, `Bce::term_of` tracks local `VarDefId`s and array/slice `.len` `PlaceId`s, but falls back to the full primitive type range for scalar struct fields (`s.pos`, `br.bit_count`).
- `Bce::place_of` already resolves multi-step struct field paths and invalidates them accurately on field writes, whole-struct assignments, and mutable reference calls (`kill_place_tree`, `kill_mut_arg`).
- Extending `Place` to track scalar integer fields of non-aliased structs allows stateful cursors/iterators/readers (such as `BitReader` in `ports/zlib`) to keep their field bounds across statements and eliminate bounds checks on `s.buf[s.pos]`.

### 3.5 Width Narrowing & Packed Storage from Refinement Bounds
- When a local variable, array element, or struct field has type `i64 where it >= 0 && it < 256` (or `u16` range), the compiler can:
  - Use narrower SIMD lanes in auto-vectorized loops.
  - Use 32-bit/16-bit division/modulo instructions instead of 64-bit division when operands are proven to fit in 32/16 bits.

### 3.6 Aliasing (`restrict`) & First-Class Lifetime Algebra (`'a >= 'b`, `'a disjoint 'b`)
- Honk's `tracked` / linear ownership and parameter lifetime labels (`buf: 'a excl F&, out: 'b MessageView&`) participate directly in the proof language (`requires 'a >= 'b`, `assert 'a disjoint 'b by ...`).
- By expressing lifetime duration (`'a >= 'b`, `'a > 'b`, `'a == 'b`) and non-overlapping storage (`'a disjoint 'b`) in contracts and assertions, the compiler both checks borrow escapes at signature boundaries and can emit C `__restrict` qualifiers on non-aliasing slice pointers to enable SIMD vectorization without runtime overlap checks.

### 3.7 Algebraic & Spec-Equivalence Rewrites
- When a pure `spec fn` or `property` proves an algebraic identity (associativity, commutativity, idempotence, or equivalence between a reference spec and a lookup table / bit-twiddling fast path), the optimizer can replace an $O(N)$ specification helper with a proven-equivalent $O(1)$ implementation or hoist pure calls out of loops.
