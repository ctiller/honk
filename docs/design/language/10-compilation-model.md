# 10. Compilation model

## 10.1 Whole program, call-graph order

Honk is a closed-world, whole-program compiler. Functions are typechecked and
specialized in call-graph order (callers before callees), so argument types,
reference roots, writability provenances, borrow rights, destination stacks,
static function values, and capability handlers are always concrete. Recursive
cycles in the call graph are the sole exception (§7.8).

## 10.2 Monomorphization

Each function is compiled once per unique tuple:
```text
(argument types, compile-time value arguments, reference roots,
 writability provenances, borrow rights, destination/target stacks and
 request kinds, static function values, capability handlers)
```
Free variables of nested functions are treated as hidden parameters (§7.5).

Inside each specialization, reference roots and assigned stack indices are
compile-time constants, and array pushes compile to direct pointer bumps of
statically known globals. Compilers may pass hidden stack indices to share
bodies across compatible contexts (§4.3, §7.4).

## 10.3 Stack assignment

Stack assignment uses a deterministic whole-program algorithm:

1. **Traversal**: traverse specializations depth-first from `main` and each
   other program (§11.3).
2. **Environment**: each specialization tracks the entry stack watermark and
   maps active nonfixed locals, by-value parameters, and in-flight returns to
   stack indices.
3. **Allocation and reuse**: assign each newly live resizable container and
   data-stack-resident variable value the lowest unused index. Indices are
   released on lexical scope exit, enabling sequential reuse across sibling
   scopes and scratch buffers inside recursive cycles (§7.8).
4. **Returns**: pending nonfixed return destinations remain active from the call
   site until consumed, ensuring safety across `return from` unwinding (§7.9).
5. **Stack count**: $N$ equals the maximum index reached plus one. Worker
   thread programs compute $N'$ via the same algorithm (§11.2).

### Frame layouts and large locals

Fixed-size locals live in registers or on the native stack. The C backend places
fixed locals and temporaries `> 4_096` bytes on data stacks using scope
watermarks, keeping large fixed locals on the native stack in recursive cycles
(§7.8). Variable-class locals live on data stacks (or native frames where safe).
Resizable frame objects (§13.2) keep their fixed prefix and tail header in the
native frame and store resizable elements on the data stack.

## 10.4 Runtime environment

At startup, the runtime reserves $N$ virtual address regions separated by
unmapped guard gaps, committing pages on demand; a global virtual-address budget
bounds concurrent workers (§11.2).
Each program (§11.3) and worker runs on a native stack holding its **budget** of
call frames (8 MiB by default on host C, or as declared by `stack(n)`, §11.3).
Frame-size and stack measurement are target- and implementation-defined ([targets §5.1](../05-reference-semantics.md#51-the-reference-checker-and-honki)).
A call into a recursive cycle past the budget fails `Check::stack` (§7.8, §9.3).
Targets without address-space reservation use index-based references and checked
bounds.

### The 48-bit size limit

A data stack reserves at most $2^{48}$ bytes; needing more fails
`Check::capacity` (§9.3). Every implementation guarantees:
* No single value exceeds $2^{48}$ bytes, and no array exceeds $2^{48}$ elements.
* Lengths, capacities, indices, and byte offsets fall in $[0, 2^{48}]$;
  `.len` and `.cap` are non-negative by construction.

Hence:
* **Overflow-free arithmetic**: `len - 1`, `i + 1`, `len * 2`, and
  `i * sizeof(T)` cannot overflow `i64`.
* **Signed defaults**: `.len` returns `i64` (§3.1) without losing range or
  unsigned wraparound in differences.
* **Type-level non-negativity**: loop ranges and mixed-sign comparisons need no
  extra checks (§6.1).

Target representation and calling conventions follow §13.

## 10.5 Bounds-check elimination

The §9.3 checks (`index`, `range`, `capacity`, `overflow`, `divide`, `convert`)
are obligations (proofs §4.1, §4.4) discharged automatically at tier `proven`
(no `by`; elidable at `-O1+`, targets §5.3) wherever built-in automation (proofs
§4.2) and the analysis below prove safety; any unproved check requires `by`
(`runtime_check()`, `fuzz()`, `sorry("...")`, or a proof), except under
`--admit` (stages §6.1). Built-in analysis discharges at least: constant indices
and capacities within static extents; index types within their array (§3.11);
indices bounded by `b.len >= a.len`; `for` indices; indices guarded by `0 <= i <
a.len` (`a[i][j]` included) while `a` and `i` are unchanged; `a.index_of(r)` and
`a.range_index(s)` where `r` or `s` either derives directly (no container load
or `bytes_of`) from an active-bounds borrow of exact array `a` (§9.2) with no
shrink, whole assignment, or shrink/reassign-capable call on `a` or an enclosing
aggregate since, is a non-null pool-relative link `in P.a` into unshrinking pool
`a` (effects §3.7, §3.9), or has exact owned storage root `o` (a local, global,
or `var` handler state, or `root struct` component thereof, after §10.2
specialization; §3.4, §9.2, effects §3.7) in which `a` is `o` or the sole
`T`-capable storage (with `T != u8`, `a` being `o`, or writable `r`/`s`, §9.5)
and either `a` is fixed `T[k]` or `o` through `a` are initialized directly by
literals, `default`, or `from_bytes` (not another call or branch result) with
`a` and its enclosing aggregates never shrunk or assigned whole directly, via a
mutable borrow, or via a handler; and repeated checks on one path.
`verified(abortfree)` (proofs §4.1, §4.4) requires every obligation in the
function and its callees (blocks judged on their body) to have tier `>= fuzz`
(`fuzz` or `proven`, forbidding `checked_fuzz`, `checked`, and `sorry`) and no
unhandled `Abort`, judged before optimization on these discharges, the facts
below, and proofs.

The analysis leverages:
* **Index types**: `I in a` values are bounded by `a.len` since `a` never
  shrinks (§3.11); indexing `b` with one requires only `a.len <= b.len`.
* **Type disjointness**: array mutations through references affect only arrays
  of the matching type.
* **Monotonicity**: grow-only arrays (`[>..]`) shrink only via `pop`, `pop_n`,
  `resize`, `clear`, or whole assignment (§5.1), so `push` preserves lower
  bounds; a local initialized `>= 0` and only incremented non-negatively while
  bounded above by `.len` preserves `0 <= i`.
* **Static roots**: references carry static roots per specialization (§9.2);
  callees without paths to a container cannot modify its length.
* **Static extents**: `T[k]` lengths and `[..k]` capacities are compile-time
  constants.
* **Total operations**: `%` on a non-negative dividend (`rem_euclid` on any) and
  completed `pop`/`pop_n` introduce non-negative and upper-bound relations.

Whole-program analysis passes the meet of proved argument facts to non-inlined
callees and invalidates only relations on reachable mutable containers.
