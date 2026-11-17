# 10. Compilation model

## 10.1 Whole program, call-graph order

Honk is a closed-world, whole-program compiler. Functions are typechecked and
specialized in call-graph order (callers before callees). Consequently, argument
types, reference roots, writability provenances, borrow rights, destination
stacks, static function values, and capability handlers are
always concrete. Recursive cycles, found in the call graph, are the sole
exception (§7.8).

## 10.2 Monomorphization

Each function is compiled once per unique tuple:
```text
(argument types, reference roots, writability provenances,
 borrow rights, destination/target stacks and request kinds,
 static function values, capability handlers)
```
Free variables of nested functions are treated as hidden parameters (§7.5).

Inside each specialization, reference roots and assigned stack indices are
compile-time constants, and array pushes compile to direct pointer bumps of
known globals. Where code-size reduction is desired, the compiler may pass
runtime stack indices to share one generated body across compatible contexts
(§4.3, §7.4).

## 10.3 Stack assignment

Stack assignment uses a deterministic whole-program algorithm:

1. **Traversal**: traverse specializations depth-first from `main` and each
   other program (§11.3).
2. **Environment**: each specialization maintains a compile-time stack
   environment with the entry watermark of stack indices and a mapping from
   active nonfixed locals, by-value parameters, and in-flight returns to stack
   indices.
3. **Allocation and reuse**: assign each newly live resizable container and
   data-stack-resident variable value the lowest unused index. Indices are
   released on lexical scope exit, enabling sequential reuse across sibling
   scopes and scratch buffers inside recursive cycles (§7.8).
4. **Returns**: pending nonfixed return destinations remain active from the call
   site until consumed, ensuring safety across `return from` unwinding (§7.9).
5. **Stack count**: $N$ equals the maximum index reached plus one. Worker
   thread programs compute $N'$ via the same algorithm (§11.2).

### Frame layouts and large locals

Fixed-size locals live in CPU registers or on the native stack. The C backend
places fixed locals and temporaries larger than 4,096 bytes onto data stacks
using scope watermarks, preventing native call stack exhaustion while
preserving value semantics. Within functions in a recursive cycle (§7.8),
large fixed locals remain on the native stack to avoid requiring per-activation
data stacks.

Variable-class locals live on data stacks (or native frames via stack
allocation where proved safe). Resizable frame objects (§13.2) retain their
fixed prefix and tail header in the native frame while storing resizable
elements on the data stack.

## 10.4 Runtime environment

At process startup, the runtime reserves $N$ virtual address regions (several
gigabytes each) separated by unmapped guard gaps. Pages commit on demand via
guard pages or kernel fault handlers. A global virtual-address budget (such as
32 TB) bounds the maximum number of concurrent worker threads (§11.2). Each
program (§11.3) and worker runs on a native stack that holds its **budget** of
call frames (8 MiB by default on the host C target, or as declared by
`stack(n)`, §11.3). How frame sizes and stack consumption are measured is
target- and implementation-defined ([targets §5.1](../05-reference-semantics.md#51-the-reference-checker-and-honki)).
A call into a recursive cycle past the budget is `Check::stack` (§7.8, §9.3).
Targets lacking address-space reservation fall back to index-based references
and checked bounds.

### The 48-bit size limit

A data stack reserves an implementation-defined amount, at most $2^{48}$
bytes; a program needing more fails `Check::capacity` (§9.3). In every
conforming implementation:
* No single value exceeds $2^{48}$ bytes.
* No array exceeds $2^{48}$ elements.
* Lengths, capacities, indices, and byte offsets fall in $[0, 2^{48}]$;
  `.len` and `.cap` are non-negative by construction.

Hence:
* **Overflow-free arithmetic**: calculations such as `len - 1`, `i + 1`,
  `len * 2`, and `i * sizeof(T)` cannot overflow 64-bit signed integers.
* **Signed defaults**: `.len` returns `i64` (§3.1) without losing usable
  range or triggering unsigned wraparound in differences.
* **Type-level non-negativity**: loop ranges and mixed-sign comparisons are
  valid without ad-hoc dynamic checks (§6.1).

Target representation and calling conventions follow §13.

## 10.5 Bounds-check elimination

The checks of §9.3 (`Check::index`, `Check::range`, `Check::capacity`,
`Check::overflow`, `Check::divide`, and `Check::convert`) are obligations in
the evidence hierarchy (proofs §4.1, §4.4) and are discharged automatically at
tier `proven` (with no written `by` clause and no runtime check emitted)
wherever built-in automation (proofs §4.2) and the analysis below prove they
cannot fail. Any check not proved automatically requires a `by` clause
(`by { runtime_check(); }` for `checked`, `by { fuzz(); }` for `fuzz`,
`by { sorry("..."); }` for `sorry`, or `by { ... }` for `proven`), except under
`--admit` (`honk0`, stages §6.1). Built-in analysis discharges at least:
constant indices and capacities within fixed or limited extents; index types
within their array (§3.11); indices bounded by a `b.len >= a.len` assertion;
`for` sequence indices; indices guarded by an enclosing `0 <= i < a.len`
(`a[i]` as a receiver too, as in `a[i][j]`) while `a` and `i` are unchanged;
and checks repeated along one path. A `verified(abortfree)` function (proofs
§4.1, §4.4) requires every obligation in the function and its callees (block
literals judged on their own body) to have tier `>= fuzz` (`fuzz` or `proven`,
forbidding `checked` and `sorry`) and no unhandled `Abort`, judged before
optimization on these discharges, the facts below, and proofs.

The analysis leverages:
* **Index types**: values of `I in a` are statically bounded by `a.len`
  because `a` never shrinks (§3.11). An index of `a` used on `b` requires only
  proving `a.len <= b.len`.
* **Type disjointness**: array mutations through references affect only arrays
  of the matching type.
* **Monotonicity**: grow-only arrays (`[>..]`) shrink only via `pop`, `pop_n`,
  `resize`, `clear`, or whole assignment (§5.1), so intervening `push` calls
  preserve lower bounds; a local initialized to `>= 0` and only incremented by
  non-negative amounts while bounded above by `.len` preserves `0 <= i`.
* **Static roots**: references carry static roots per specialization (§9.2);
  callees without paths to a container cannot modify its length.
* **Static extents**: `T[k]` lengths and `[..k]` capacities are compile-time
  constants.
* **Total operations**: modulo (`%`) on a non-negative dividend (`rem_euclid`
  on any dividend) and completed `pop`/`pop_n` introduce non-negative and
  upper-bound relations.

Whole-program compilation propagates facts across calls: call sites pass the
meet of proved arguments to callees, and call-graph fixpoint analysis
invalidates only relations on reachable, mutable containers.
