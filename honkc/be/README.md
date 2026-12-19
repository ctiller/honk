# `honkc/be`: honk's own backend

Machine code for `lower(p, target)` ([targets §5.3](../../docs/design/05.3-compiled-code-and-lower.md)),
targets HostC (the C emitter, `honkc/cg`), X86 (x86-64), Aarch64 and SpirV.
A compiler's internal representations are its own (§5.3): everything here is
implementation, measured by the acceptance suite. Inspiration: Cranelift
(CLIF, VCode, regalloc2), LLVM (MC layer, object writers).

## Pipeline

```
checked, specialized, effect-lowered program (honkc core AST)
  -> honkc/opt: typed tree folding, inlining and loop transformations
  -> honkc/bce: bounds-check analysis
  -> C emission (honkc/cg), or the native path below:
  -> opt/metadata_pass, opt/stride_pass: checked plans on the final typed tree
  -> be/lower:  AST -> IR                  (mirrors honkc/cg, per node kind)
  -> be/ir:     SSA IR, verified           (printer, interpreter for tests)
  -> be/opt:    IR passes, each validated: fold, simplify, dce, mem2reg, cse, licm
  -> be/x64, be/a64: instruction selection -> VCode (virtual registers)
  -> be/ra:     register allocation (linear scan first) -> physical regs
  -> be/x64, be/a64: encoding -> Code (bytes + relocations + labels)
  -> be/obj:    ELF64 (Linux) or AMD64 COFF (Windows)
  -> system linker with the C runtime (crates/honk0/src/runtime) at first
```
SpirV gets its own path from the IR: `be/spv` (below) makes a SPIR-V
compute module, run by `--backend spv`.

`honkc/opt` is the existing semantic middle layer shared by C and native
compilation. Rewrites that depend on Honk ownership, array identity, active
enum variants or effects belong there, while those facts are still available.
Sharing array metadata across source accesses needs evidence that intervening
writes, calls and reference rebinding cannot invalidate it; tree similarity
alone is insufficient.

The native path now collects independently validated metadata-reuse plans on
the final typed tree before constructing byte IR. Within a read-only,
by-reference match arm, an earlier `.len` can supply the length and element
base for a later literal index of the same inline ULEB-prefixed array field.
Plans carry exact specialization, binder, region, field and node identities;
unknown syntax, calls, writes and control flow reject the whole arm. The
consumer preserves receiver evaluation, coercions, arithmetic and bounds
checks. C does not consume these plans yet; cross-call reuse remains future work.

`opt/stride_pass` also proves complete read-only enum iteration bodies of the
form `ownedScalar += match element`. Each concrete variant must occur exactly
once. Fixed integer payloads supply their known extent; a final ULEB array can
supply its end through an existing validated metadata snapshot. The independent
validator checks actual owned declarations, final binder and enum identities,
all arm effects, layouts and snapshot dependencies. Calls, mutation, rebinding,
exits, defers, padding and unsupported fields reject the whole loop. Lowering
consumes each arm's extent at the original advancement point after cleanup;
iterator head rereads, length tests and moved-storage repair remain intact.

The semantic stage currently leaves the tree intact and passes explicit
validated plans to lowering. Internal
[metadata](../opt/testdata/metadata_reuse/README.md) and
[stride](../opt/testdata/stride_reuse/README.txt) tests check the plans' outcomes
and deliberately corrupted validation evidence; the validators run in every
`--backend ir`/`x64` lowering, and a failure fails the run.
`--opt-stats` reports validated groups and arm plans; machine-code
inspection and measurements are needed to establish the actual benefit.

### Optimization levels and `--trust` (tools §7.1, targets §5.3)

Every closed check (a node's `nobc` or `nonneg`, set by bce, by the
prover, or by a written proof) carries the evidence tier its closing
rests on (core `Node.ev`, from the driver's `stage_ir_opt.honk`
`node_tiers`): the weakest of the obligations of its function, of every
function it calls (their `ensures`), of every caller of a function with
a `requires` (the discharge its body assumes), and of any obligation not
local to a function (a refinement, a demand). Once the evidence rule has
judged the program, `fix_evidence_run.honk`'s `level_marks` keeps a mark
only where the level lets its tier drive optimization: none at `-O0`,
`proven` at `-O1`, any at `-O2`. So the C backend, which reads the marks,
elides only those checks; `be/lower` records the facts of the marks left
at that tier, and `be/opt` uses the facts its level trusts
(`Config.facts`, `Config.min`).

Each optional pass declares its status (driver `stage_passes.honk`,
`be/opt/opt.honk`'s `pass_status`). `--trust=verified` refuses to build or
run (tools §7.1: no pass here is proved against `honki`), so it selects
among these only for `check` and a compile-time `lower`, where it runs
those declared proved or validated:

| pass | where | status |
|---|---|---|
| front-end optimizer: inlining, base-case copying, loop shaping | `honkc/opt` (`opt_mod.honk`) | unverified: no validator |
| reachability; tail-recursion elimination, which gives `become` its frame; folding (with nothing inlined), which gives literal expressions their meaning (language §6.2, §6.3) | `honkc/opt` | required: runs at every trust |
| aggregate pack, global scalars, metadata reuse, stride reuse, pool origin | `honkc/opt/*_pass.honk` (driver `stage_ir.honk`) | validated: each plan accepted by its own checker (`*_check.honk`, `pool_origin.honk`'s `check`) |
| every `be/opt` pass, `vector` included | `be/opt` | validated (`pass_note` names each validator) |
| the C backend (`cg`) and the host C compiler; `be/lower`, isel, `be/ra` | | the backend itself, not an optional pass |

None of the passes outside `be/opt` transforms code on evidence: the
front-end optimizer only copies marks into what it inlines (before
`level_marks` filters every node), and the semantic passes read none, so
the level needs no other say over them.
`lower-emit` (a `lower(p)` site's bytes) runs at the level and trust of
the build that asks for it.

Representation lowering remains in `be/lower`: packed layouts and ULEB
decoding are target-independent, but already below Honk tree operations.
The single-byte ULEB fast path belongs here. Scalar SSA cleanup belongs in
`be/opt`; instruction choice, register allocation and encoding belong in the
machine backend. Semantic facts should reach these stages with their evidence,
rather than require rediscovery from emitted loads and branches.

## Modules and their contracts

Each module has a demand file `honkc/demand/be_<module>.honk` before its
implementation (stages §6.2), and stays independent of the rest of honkc
except `be/lower`. Files obey the 750-line cap and honkfmt (new files are
canonical: `honk0 run honkfmt/main.honk -- <file>`).

* **`be/types.honk`** (shared, below): `Ty`, `Reloc`, `RelocKind`.
* **`be/ir`**: functions of blocks with block parameters (no phi), values
  numbered per function, instructions over `Ty` (Cranelift-like: `iconst`,
  `iadd`..., `icmp`, `brif`, `jump`, `br_table`, `load`/`store` with a size
  and offset, `stack_addr`, `sym_addr`, `call`, `call_indirect`, `return`,
  `trap`). Builder API, verifier (SSA dominance, types), a text printer and
  parser (`.clif`-like, for golden tests), and an interpreter (the oracle
  for `be/lower` and the target pipelines). A fact side table (after
  Cranelift's proof-carrying code): value ranges and known bits,
  instruction flags (no wrap, nonzero divisor, nonnegative operands, no
  trap), function attributes (memory effects, willreturn, nounwind,
  per-parameter noalias and no-write), each with its evidence tier
  (`proven`, `fuzz`, `sorry`); printed and parsed, checked by the verifier,
  and asserted at run time by the interpreter in its fact-check mode
  (`interp_facts.honk`): value ranges and known bits, the instruction
  flags, and memory effects (a read-only or read-none call's stores).
  Willreturn, nounwind, noalias and no-write are not asserted, so
  the interpreter's fact assertions do not test them: a noalias fact rests on its
  producer's argument alone (`be/lower`'s on the data-stack tops, in
  `facts.honk`: memory only the runtime reaches).
  Loads are not speculative and have no effect but their result: a
  `load` runs only where it reads memory the program holds. Every check
  is explicit (`be/lower` emits a compare and a `trap`/`trapz`/`trapnz`
  or a branch before an access that could fall outside), and running out
  of native stack is caught by an explicit probe (`stack_check`, whose
  fault on the guard is the check), never by an ordinary load faulting.
  So every pass may delete a load whose result is unused, and may
  reorder loads among themselves; no pass may make a load run where it
  might not read held memory (licm moves one only where it cannot trap
  or would have run anyway, hoist.honk), nor turn a check into a load
  that faults. The
  interpreter's trap on a load outside memory reports a broken producer
  or pass; it is not behaviour a pass must keep. An address made from a
  stack slot's or data object's address accesses only that object's
  bytes (hoist.honk's disjointness rules rest on this).
* **`be/opt`**: passes between `be/lower` and selection, each declaring its
  status (proved, validated, unverified; "Toward proving refinement").
  All are validated per compilation: a validator compares the function
  before the pass (a snapshot, `vsnap.honk`) with what the pass left, and
  a failure fails the build. `fold` removes the checks `be/lower` emits
  with the facts that close them, and decides an `icmp` its operands'
  bounds (constants, trusted Range facts) decide (each rewrite re-checked
  against the fact it used); `simplify` applies algebraic identities
  (`x + 0`, `x * 1`, `x & -1`, `x | 0`, shifts by 0, double negation,
  extends of constants), copies (same-type bitcasts) and drops dead or
  single-valued block parameters (`vsimp.honk` derives each equality
  again); `dce` (unreachable blocks, unused pure instructions, jump
  chains; `vpass.honk` matches old blocks and instructions in order);
  `mem2reg` turns stack slots whose address does not escape into block
  parameters (pruned SSA; `vm2r.honk`: an independent dataflow over the
  slots' fields checks each replaced load and each new parameter's
  incoming values and facts); `cse` (re-checked from its witness pairs)
  includes full-width scalar store-to-load forwarding, within a block
  and from a block that dominates the load's past blocks that leave the
  bytes alone (`sfwd.honk`; `vsfwd.honk` independently checks addresses,
  intervening writes on every path, and preserved instruction order
  against a snapshot), and `licm` (moved
  instructions pure and fact-free); `wcache` keeps a parameter's word
  that the function stores (the length in a resizable array reference's
  header, a `Header` parameter; a word behind an excl reference, a
  `NoAlias` parameter: a cursor) in a cache slot, which `mem2reg` then
  makes a value: its loads and stores use the cache, published before
  whatever may read the word another way (a call, a return, an access not
  shown disjoint) and loaded again where the function would load it next
  (before a loop whose header reads it; for a header's word, after
  whatever may write it) (`vwcache.honk`: the old instructions in place,
  and a dataflow showing that memory or the cache holds the word wherever
  it is read); `wfwd` forwards an 8-byte word's
  value across blocks, through a block parameter where its predecessors
  leave different values, the stores staying (`vwfwd.honk`: its own
  dataflow over the snapshot gives each removed load its value and each
  such parameter its arguments); `reassoc` sums an add's tree of
  adds, subtracts and constant multiples again in a cheaper order
  (`a * 2 + b * 2` as `(a + b) << 1`, `(p + 12) + 4` as `p + 16`;
  `vreassoc.honk` derives each rewritten root's sum from the snapshot
  and from the new instructions and compares them leaf by leaf);
  `vector` (last, for
  x86-64 alone: Config.vector, always on) gives a
  counted loop of lanewise int work on loads, stores and sums a 16-byte
  vector loop behind a run-time guard, the loop finishing what is left
  (`vvec.honk`: the guard's conditions and the vector body lane by lane
  derived again from the scalar loop; be/a64 selects no vector types, so
  its tests skip a module with them). Each validator has
  a test that breaks its pass on purpose (`Config.break_pass`). The
  optimization level and `--trust` (tools §7.1, targets §5.3) choose
  the facts and passes: `-O0` no fact and every check kept (the front
  end's closed checks too), `-O1` `proven` facts, `-O2` facts of any
  tier; under `--trust=verified` (which reaches here only through
  `check` and a compile-time `lower`) be/opt does not run. Debugging
  knobs: on `--backend ir` the interpreter always asserts every
  trusted fact after be/opt (the passes' own included), `--opt-stats` (what the
  passes did), `--opt-dump`, `--opt-verify-each` (be/ir's
  verifier after each step; always on in `be/opt/test.honk`) (driver:
  `stage_ir_opt.honk`). The pipeline is data (`be/opt/pipeline.honk`:
  steps, `repeat(n, slots) { ... }` and `when(pass) { ... }` items, one
  driver loop in `pipeline_run.honk`); `honkc --print-pipeline` prints it.
  Every pass has its own registry entry (`opt.honk`), so `; skip:` can
  name it; a pass with a host (`pass_host`: split_slot under mem2reg,
  sfwd and dse under cse, tailsink under sink, dead_slots under dce,
  fold_select, plain and zero_guard under fold, select_uses under
  simplify, selfinline and baseinline under inline) is skipped with its host.
  `be/lower` records Range facts on values read from storage of index
  and refinement types (the driver hands it the refinements' bounds,
  read from their predicates before erasure loses them).
* **`be/x64`**, **`be/a64`**: an assembler layer first (encode one machine
  instruction into `Code`, labels and fixups, relocations), then
  instruction selection from IR to VCode and emission after allocation.
  SysV AMD64 and AAPCS64. [Windows x64](../README.md#windows-executables-from-x64)
  uses SysV internally and Win64 at the DLL boundary.
* **`be/ra`**: target-independent register allocation over VCode
  (liveness, linear scan with splitting/spilling; later regalloc2-style).
* **`be/obj`**: object files from sections, symbols and relocations:
  ELF64 for x86-64 and aarch64, AMD64 COFF for PE32+.
* **`be/spv`**: a verified module (be/lower's, native) to a SPIR-V 1.3
  GLCompute module of one invocation (`demand/be_spv.honk`). Memory is one
  StorageBuffer of 32-bit words, the heap, which an IR address indexes by
  byte (`mem.honk`: any-alignment loads and stores of 1 to 8 bytes as
  word reads and read-modify-writes, bounds checked without a branch;
  outside the heap, heap_oob). Data objects sit at fixed offsets, each
  function's stack slots in a static frame (a recursive function's on
  the save stack, `rec.honk`), the data stacks after them, 4 MiB apart
  with a guard gap. Control flow without a structurizer: the entry point
  is one loop whose round runs one case, chosen by two levels of
  OpSwitch (`disp.honk`); every reached function's blocks and the
  continuation after each call are cases (`func.honk`). A call is a jump
  that leaves its continuation's case in the callee's return variable,
  so nothing is a SPIR-V call (a Vulkan compiler inlines every call,
  multiplying code by call sites); a call that may come back to its
  caller (recursion, SPIR-V having none) pushes the caller's variables
  on the save stack first. Values crossing cases live in Function
  variables. Floats are IEEE (`NoContraction`, SPV_KHR_float_controls,
  division by zero spelled out). Runtime functions are IR text parsed
  into the module (`rt*.honk`: output, int and float formatting, memory,
  failures, catch frames, exact float functions) over a few intrinsics
  the generator emits (`intr.honk`, `words.honk`); one it does not serve
  is unsupported, named. A second buffer (ctl) gets the end of the run,
  the status and the output.

## Shared types

`be/types.honk` holds what crosses module lines:
`enum Ty { I8, I16, I32, I64, F32, F64, I8x16, I16x8, I32x4, I64x2, F32x4, F64x2 }`
(addresses are `I64`; the last six are 128-bit vectors, SSE2's and NEON's
widths, lane 0 lowest in memory, which only be/opt's vectorizer makes),
`enum RelocKind { Abs64, Pc32, Plt32, GotPcRel, A64Call26, A64Jump26,
A64AdrPrelPgHi21, A64AddAbsLo12Nc, A64LdSt64AbsLo12Nc }`, and
`struct Reloc { at: i64, kind: RelocKind, sym: i64, addend: i64 }`
(`sym` an object's symbol id, be/obj).

## Testing

Each module's tests are a program run with `honk0 run` (or a honkc-built
compiler's `run`); every check states its oracle.

| entry | oracle |
|---|---|
| `be/ir/test.honk` | hand-worked `; run:` lines (facts asserted under `; check-facts:`), text round-trips |
| `be/opt/test.honk` | hand-worked `.opt` goldens; `; run:` lines on the interpreter before and after (`; check-facts`: with every trusted fact asserted); `; break:` cases, each pass broken on purpose and its validator required to notice |
| `be/opt/sfwd_test.honk` | store forwarding vs interpreter outcomes, float bit patterns, traps, and forged witnesses; [fixture command](testdata/opt/sfwd_component/README.txt) |
| `honkc test --backend ir` over the suite | the interpreter asserting every trusted fact after be/opt |
| `be/x64/test.honk` | GNU objdump, hand-derived bytes, linked runs |
| `be/x64/isel_test.honk` | IR interpreter vs native runs (cc-linked) |
| `be/a64/test.honk` | Arm ARM fields, `llvm-mc-20` |
| `be/a64/test_isel.honk` | IR interpreter vs the A64 simulator (`be/a64/sim*.honk`, decoding the words independently of the encoder); ld.lld + llvm-objdump-20 |
| `honkc test --backend a64` | acceptance suite on the A64 simulator; runtime calls are `HLT #k` stubs served by `be/a64/simhost*.honk` |
| `be/spv/test.honk` | IR interpreter vs the module run on a Vulkan device (program arguments `--spv-runner=<runner>`, `--honkc=<honkc>`); naga's SPIR-V reader and validator (`--naga=<naga>`) |
| `honkc test --backend spv` | acceptance suite on a Vulkan device (`--spv-runner=<runner>` names a runner, `VK_ICD_FILENAMES` the driver: lavapipe here); unsupported cases ranked by reason |
| `be/ra/test.honk` | regalloc2-style checker, register-machine execution |
| `be/obj/test.honk` | cc link and run, readelf/objdump goldens, ld.lld |
| `be/obj/coff_test.honk` | AMD64 COFF layout, link and run on Windows |
| `be/lower/ffi_test.honk` | Linux x64 foreign memory copies into builders |
| `be/x64/pe_test.honk` | Win64 DLL calls in a PE32+ executable |

* [Goose benchmark equivalents and comparison runner](testdata/bench/goose/run.py)

The `particles` and `particles_scalar` rows preserve Goose's separate vector
and component-by-component updates over the same AoS layout and random stream.
The `graph` and `graph_csr` rows retain the separate linked-pool and two-pass
CSR representations, including bounded vertex/edge indices, identical RNG,
four BFS traversals and runtime length assertions. Handler-owned arrays replace
Goose's mutable globals. `blur_rows` preserves the four per-row slices and
runtime length assertion of Goose's row-slice kernel. `words` and
`words_dictionary` retain packed word storage and borrowed slice keys, using
respectively the same open-addressed table and standard dictionary algorithms.
The runner checks identical
output at each selected upstream size before timing.

This host has no aarch64 machine or `qemu-aarch64` and no `spirv-tools`
(SPIR-V runs on lavapipe, Mesa's CPU Vulkan driver, and naga reads it):
aarch64 code runs on the A64 simulator (`be/a64/sim*.honk`) until one is
available; `--backend a64` runs the acceptance suite there, with the
runtime's `gs_*` functions served by the host (`be/a64/simhost*.honk`).
End to end, `honkc test` with the native backend selected runs the
acceptance suite (the contract), as the C backend does today.

## Toward proving refinement

Once `honki` is complete, the backend's goal is a proof that compiled code
refines `honki`'s big-step semantics (targets §5.1, §5.3). Translation
validation comes first, proved passes later. Work here keeps that open:

* **Formal semantics per level.** `be/ir`'s interpreter is the IR's
  executable semantics (to go to Lean as `honki` does, via `honkic`); the
  A64 simulator (`be/a64/sim*.honk`) serves `--backend a64`; the machine
  models in `machine/` (x86-64, aarch64; tape for undefined results,
  fuzz-validated) are the trusted base the proof is stated over.
* **Small passes, each with a validator.** `be/ra`'s checker validates
  register allocation; isel and `be/opt` get the same (symbolic
  per-block equivalence, facts justified at each use).
* **Facts keep their justification.** A backend fact names the obligation
  and evidence tier that established it, so refinement can be stated as
  "unless a `sorry` or `fuzz` fact was false" (§5.3's holes).
* **Explicit traces.** Externs (output, platform capabilities, the tape)
  are the events refinement relates, as `honki`'s output trace does.
* **Verified and unverified output** (owner, 2026-11-20). Each pass
  declares its status: proved, validated per compilation, or unverified.
  A verified build runs only the first two and can carry its evidence;
  an unverified build may also run desirable passes that are hard to
  prove. This axis is independent of which evidence tiers facts may come
  from (`docs/findings/optimization-levels-evidence.md`).
* **Differential testing now.** Each program in the acceptance suite run
  under `honki` and under `--backend ir`, `--backend x64` and
  `--backend a64` agrees.
