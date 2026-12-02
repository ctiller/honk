# Verifying `honkc` against `honki` in Honk

Direct pass-by-pass refinement verification of `honkc`'s x86-64 backend against
`honki` (targets §5.1, §5.3), written and checked in Honk using `honkc/proof`.

## 1. Refinement statement

For every program `p` accepted by `honki` (with platform effects `Os` handled
by pure tape-driven Honk handlers and `honki`'s stack model parameterized by
`p`'s emitted x86-64 frame sizes per §5.1), every machine tape `t_m`, and
every machine fuel `fuel_m`:

* If `x64m::run(compile(p), init, t_m, fuel_m)` terminates with outcome `o`
  (return value / exit status, unhandled `Check` kind, or `Abort`) and output
  trace `tr`, then there exist `t_h` and `fuel_h` such that `honki` on `p`
  either ends with the same `o` and `tr`, or ends in `OUT_REQUIRES` or
  `OUT_HOLE` (`sorry`/`fuzz`/`--admit`).
* If `x64m::run` exhausts `fuel_m` with partial trace `tr`, then there exist
  `t_h` and `fuel_h` such that `honki` produces a trace with prefix `tr` (or
  ends in `OUT_REQUIRES` or `OUT_HOLE`).

## 2. Five-layer chain and `-O0` baseline

Refinement composes across five executable semantics:

| Layer | Representation | Semantics | Pass verified into next layer |
|---|---|---|---|
| L0 | Checked `honki` AST (`hast::Ast`, `hchk::Prog`) | `honki` | Unified AST bridge (`honki` AST -> `core`) + `erase`, `le`, `tc` |
| L1 | Elaborated monomorphic `core` AST | `verify/l1/` | `be/lower` |
| L2 | SSA IR (`ir::Ir`) | `honkc/be/ir/interp.honk` | Plain `-O0` `isel` (no `isel_fold`) |
| L3 | Virtual-register `VCode` | `honkc/be/x64/vcode_interp.honk` | `Alloc.Spill` (no `ipra`, no `Ion`) |
| L4 | Allocated `VCode` + `ra::Out` | `honkc/be/x64/vcode_interp.honk` | `emit` (no `frameless`, no reorder) + ELF relocation |
| L5 | Flat relocated x86-64 bytes + `.honk_traps` | `machine/x64/` (`x64m`) | Hardware-fuzzed against host x86-64 silicon |

* **Unified front-end bridge**: the verified path ingests `honki`'s parsed AST
  into `honkc/core` rather than proving two lexers/parsers equivalent.
* **No shadow copies**: proofs target the real executable Honk functions in
  `honki/`, `honkc/`, and `machine/x64/`, wrapping capabilities with `with` at
  `/ {}` proof entrypoints.
* **Effects eliminate syscalls**: `Os = { Stdio, Fs, Env, Process, Clock,
  Random }` are handled by pure Honk handlers lowered by `le`. Remaining
  low-level `gs_*` memory/trap helpers sit behind a small abstract host
  boundary initially and are progressively replaced by pure Honk/IR lowering
  (as `be/spv/rt*.honk` does) until emitted x86-64 code has zero external calls.
* **Package layout**: `machine/x64/` imports only stdlib; `verify/` imports
  `honki`, `honkc`, and `machine/x64` (keeping `honki` out of `honkc/main.honk`
  so `honk0` bootstrap stays within its 13 GB memory cap).

## 3. Growing `honkc/proof` (certificate-ready)

`honkc/proof` is extended in lockstep with what the proofs require:

1. **Explicit `by { ... }` proof structure**: `match` case splits, `let`
   bindings, `calc` inside `by`, `forall`/`exists` introduction and
   instantiation, and structural equality over structs and enums.
2. **Capabilities and mutable state**: symbolic reasoning through static `with`
   handlers and `&`-threaded state parameters.
3. **Array/memory theory**: read-over-write (`a[i := v][j]`) and disjoint
   region framing.
4. **Certificate-producing `bv_decide`**: bit-blasting fixed-width (8/16/32/64)
   wrapping arithmetic, bitwise ops, shifts, and flags into CNF solved by a
   CDCL solver emitting RUP/LRAT certificates, checked by an independent
   in-Honk RUP verifier and adversarial `_reject` suites, then wired into
   `honkc/kernel` artifacts.

## 4. Ratchet roadmap

1. **M1 — `x64m` integer/memory/control/stack core**: `machine/tape.honk`,
   `machine/x64/` byte decoder and SDM-cited rules for all integer instructions
   `honkc/be/x64` emits, native x86-64 hardware fuzz harness with witness-tape
   search and shrinking, and checked-in `machine/x64/evidence/*.honk` closed
   `verified(proven)` proofs verified by `honkc check`.
2. **M2 — Minimal `-O0` pipeline, `L1`/`L3`/`L4` semantics, and AST bridge**:
   `honkc` pass-selection gating for the clean `-O0` baseline (`Alloc.Spill`,
   no `isel_fold`/`ipra`/`frameless`), `VCode` interpreter, `honki -> core`
   AST bridge, `L1` interpreter, and differential agreement `honki == L1 == L2
   == L3 == L4 == x64m` on the vertical slice.
3. **M3 — `honkc/proof` upgrades**: `by` constructs (`match`/`let`/`forall`/
   `exists`/struct-enum eq), static `with` + `&` state reasoning, array/memory
   read-over-write, and certificate-producing `bv_decide` with independent RUP
   checker and `_reject` tests.
4. **M4 — End-to-end `-O0` vertical slice proved in Honk**: prove all five
   links and their composition on the core Honk subset (integers, locals,
   `if`/`while`, direct calls, `Check::overflow`/`divide`, pure `Stdio`
   handler).
5. **M5 — Widen `-O0` language coverage**: structs/enums, arrays/slices/pools,
   references, recursion + `Check::stack` frame-size hook, `with Check`/`Abort`
   and user effects, globals, SSE2 floats, packed SSE2/SSE4.1 SIMD, and pure
   Honk lowering of remaining `gs_*` helpers.
6. **M6 — Ratchet optimizations & kernel certification**: prove and re-enable
   `isel_fold`, `frameless`, `Alloc.Ra`/`Ion`, `ipra`, and `be/opt` passes one
   by one, and export all proof certificates into `honkc/kernel`.
