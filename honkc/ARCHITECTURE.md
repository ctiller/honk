# honkc: theory of operation (draft for review, round 2)

What honkc's layers are, what each guarantees, how each is inspected, and how
passes are built. It governs the compiler's internals only: the language and
its observable behaviour are the design docs' (`docs/design/`), and the
reference for that behaviour is honki (05.3). Every representation here is
honkc's own (targets §5.3).

## 1. Principles

1. **Every layer has a syntax.** Each representation can be printed; the ones
   passes run on can also be parsed, so a pass's input and output are files to
   read, diff and snapshot. Where printing loses state a pass reads, that state
   is either printed or removed (§2, L2).
2. **Every layer has a verifier, and an oracle where one can exist.** The
   verifier states the layer's invariants and runs after every pass. The oracle
   executes the layer (an interpreter or simulator) or, failing that, the
   layer's output is checked end to end against honki.
3. **Passes are small and validated.** A pass does one kind of rewrite and has
   a one-paragraph statement (when it applies, what it produces, why the result
   is equal) and a validator that re-derives the statement from before and
   after. Analyses are helpers, not passes: a pass is the unit whose before and
   after are both valid programs of its layer.
4. **Pipelines are data.** A pass order is a printable list, the same one the
   driver, `--print-after=<pass>` and the golden tests use, so a regression
   bisects to one pass and one file.
5. **Shaped for porting.** The IR and machine layers follow Cranelift's
   closely enough to port its algorithms, adopting its representations where a
   port needs them (§4).

## 2. The layers

| Layer | Representation | Text today | Verifier today | Oracle |
|---|---|---|---|---|
| L0 Surface | core pool tree after load/resolve | `honkc dump` (d0, Honk source; omits prelude and stdlib decls) | none separate (resolve is a pass) | none: dump to parse round trip not tested |
| L1 Elaborated | the same tree after erase, le, tc, opt, bce: live FnSpecs, types, rights, roots, `nobc` | d0 is a port of honk0's `check --dump-after <stage>` but is wired only after load | none stated | end to end against honki (honk0 is no oracle for opt: it runs the same ported passes) |
| L2 IR | be/ir: CLIF-like SSA (deviations below) with facts | print and parse, round trip tested | `be/ir/verify`, once after the whole be/opt pipeline | `be/ir/interp`, asserting range/known/insn facts and ReadOnly/ReadNone (not WillReturn, NoUnwind, ArgMem, NoAlias, ParamReadOnly) |
| L3 Machine | VCode: MInst + ra::Func | a64 print only, in testdata | `ra::verify` (the ra::Func half) | none local: isel_check (x64, its own modules) and the a64 sim test L2 to L5 end to end |
| L4 Allocated | VCode + ra::Out | none | `ra::check` (x64 only; a64 is unchecked) | ra's test_exec on its own cases |
| L5 Code | bytes, relocations, objects | objdump goldens | encoder tests vs objdump | native run |

**Consumers fix the layering.** Two consumers read L1: be/lower and the C
emitter (honkc/cg), which emits C from the tree and never reaches L2. bce runs
on the tree after honkc/opt has inlined, and reasons over the inlined bodies.
So the tree is not just a front end:

- **honkc/opt's honk0 ports** (fold, inliner, basecase, TRE, reassoc, loop
  shaping; unvalidated) stay on the tree while cg needs them: TRE is how cg
  makes a self `become` a loop, loop shaping's marks are read only by cg, and
  the tree inliner feeds bce. They move to L2 only with a C path built on L2
  and an interprocedural bce, which this document does not propose.
- **honkc/opt's plan producers** (metadata, stride, global scalar, aggregate
  pack, pool origin, relative null, non-null reference) each have an
  independent checker and adversarial tests, and be/lower re-validates them at
  the point of use. They are lowering directives keyed on tree identities
  ("reuse this producer's slots"), not facts about values: L2's facts never
  change what an instruction does and cannot say "this load equals that one" or
  "no write reaches this header". They stay directives.
- **bce's conclusions** reach L2 as facts at tier `proven` by default
  (be/lower facts.honk), while bce itself is unvalidated. Its facts get their
  own tier, or bce a checker, before more is routed through facts.

**L1 text.** Hook d0 after le, tc, opt and bce (`--dump-after`, as honk0 has),
printing each live spec monomorphic with types, rights, spec names, lowered
handlers and `nobc` marks. Print-only, with golden snapshots per stage; parsing
it back is not planned. The L1 verifier is a named list of invariants
(written down as part of this step), checked after each stage.

**L2 is CLIF-like, not CLIF.** It differs in text (`call %f` without function
references, `sym_addr`, `data` and `declare` lines, no calling conventions,
memory flags or source locations) and in ops (`inarrow` truncates where CLIF's
narrows saturate, `reduce_add`, `data_addr`, function-level facts). It already
has `trapz`/`trapnz`. Policy: keep the non-CLIF ops where Honk needs them, and
spell anything CLIF has as CLIF does. Three pieces of L2 state are not printed
but read by passes: the ZeroEq event table (relative-null transport), a fact's
`why`, and `body_generation`. Each is printed or retired before L2 goldens are
claimed complete.

**L3 and L4 text.** VCode text for x64 and a64 (MInst plus operand
constraints), parsed as well as printed, and allocated VCode (locations and
edits). The L3 verifier extends `ra::verify` with MInst-level checks;
`ra::check` runs on a64 too. A VCode interpreter would give L3 a local oracle;
until then isel bugs are found end to end.

## 3. Passes and pipelines

be/opt already has a validator per pass and goldens per pass
(`be/testdata/opt/<pass>.clif` and `.opt`, `brk_<pass>.clif` break cases).
What it lacks:

- **a data pipeline.** `optimize()` is a hard-coded sequence with conditional
  re-runs (fold_dce after unroll, nowrap, lockstep, ifconv when they changed
  something; up to four mem2reg rounds; zero_guard and select_uses
  interleaved). Tests select passes with `; skip:` lists against that sequence.
  The pipeline becomes a list, re-runs become explicit `repeat(...)` items,
  and a test names the passes it runs.
- **per-pass verify.** `ir::verify` runs once at the end; it runs after each
  pass.
- **validators for every step.** `drop_unreachable` and `zero_drop` have none,
  and `pass_status` reports every pass Validated unconditionally.

Large passes are split where the intermediate states are valid programs: an
analysis becomes a helper, a rewrite stays one pass with one validator.
combine (byte-load trees, and rotates) is two rewrites and becomes two passes.
promote is one rewrite (a header parameter is stale until the accesses are
rewritten and exit stores placed) and stays one, its analyses moved out.

## 4. The back end, shaped for porting

- **IR.** Keep be/ir CLIF-like as above, adding memory flags when a ported pass
  needs them.
- **Instruction selection.** x64 isel today decides folding in a use-count
  pre-pass over a coarse instruction set (Alu with an op field, DivCheck,
  TrapIf, StackCheck). Porting Cranelift's `lower.isle` rule by rule means
  adopting its x64 instruction set and sinkable-load model as well; the plan is
  that adoption, rule by rule, with VCode text making each rule's output
  snapshot-testable.
- **Register allocation.** ra::Func uses regalloc2's operand kinds
  (Use/Def/EarlyDef; Reg/Any/Stack/Fixed/Reuse) and block-parameter edges, but
  not all of its model: no late uses, two register classes, and ra::Out allows
  critical edges (an edit block per edge), annotates edits with the value moved
  (which ra::check verifies), and has `param_locs`, `callee_saved` and 8-byte
  slots (16 in vector functions). The allocator is replaced by a port of
  regalloc2's (live ranges merged into bundles, backtracking with splitting,
  spill-slot allocation, move insertion and redundant-move elimination), with
  critical edges split before allocation and ra::Out and ra::check adapted to
  its output.
- **Measurement.** `bench/icount.c` counts executed instructions per address.
  On lru at 200000 operations (commit 8e8c01bec), honk-x64 runs 225
  instructions per operation where Goose's clang build runs 84; 75 of honk's
  are stack stores (21.6), stack loads (24.5) and register moves (29.1), against
  Goose's 13. Allocator work is judged by these counts as well as time.
- **Peepholes.** Cranelift's mid-end rewrite rules port as L2 passes, each with
  a validator.

## 5. Native stacks and guard pages

Scope: the native targets on hosted operating systems (x64 and the C backend
on Linux first). The interpreter, the a64 simulator and SPIR-V keep their
explicit checks and models.

**What §9.3 allows.** The explicit check before a call into a recursive cycle
may be omitted wherever the `stack` operation in force is exactly
`native_stack_overflow_abort()` (09.3); under a `with Check` member for `stack`
it stays, at the call, where the spec places it. Handler installations are
specialized statically (§10.2), so this is decided per specialization at
compile time. 03.3 and 07.8 say the check is omitted only under a proven
depth bound; the two texts disagree (findings: check-stack-omission). Until
that is ruled on, this section's omission applies only as 09.3 states it.

**Guard pages, for every native stack.**

- Each program's native stack (the main program's included) and each worker's
  is a mapping the runtime makes: guard, then headroom, then the budget
  (`stack(n)`, else the target's 8 MiB). The headroom (128 KiB today) stays
  outside the budget, so runtime and C library code never fault inside it.
- The guard covers the largest frame that can skip it, or frames larger than
  the guard are probed (as Cranelift's probestack): a single 4 KiB page is not
  enough (in-cycle frames of 4 KiB and more exist; tests use `i64[512]`).
- Workers get their mapping with an explicit `PROT_NONE` guard (glibc adds none
  to a caller's stack), sized for the runtime's TLS, and are unmapped by a
  reaper after the detached thread ends.
- Data stacks already have guard gaps; the x64 backend's are added to the
  fault handler's regions (today a hit there is a raw SIGSEGV, not status 70).

**What a fault does.** The handler, on the thread's alternate stack, reports
`native call stack overflow` and exits 70 for a native-stack guard hit, as
today. It does not jump to a catch frame: recovering from an asynchronous fault
inside runtime or library code (malloc's lock, the threads mutex, a half-done
append) is not safe, and the innermost catch frame at the fault is not the
handler the spec names. So:

- where the default handler is in force, the check is omitted and the guard
  makes it, ending the process;
- where a `stack` handler is in force, the explicit check stays;
- in a contained worker, native exhaustion must end only that worker (11.2):
  explicit checks stay in code reachable from a contained worker's entry until
  containment of a fault in generated code (a PC-range table, an unblocked
  signal mask, no allocation) is designed and reviewed. That design comes back
  as its own proposal.
- C exports run on host stacks and keep their checks; Windows keeps explicit
  checks until its path (vectored handler, `_resetstkoflw`) is designed.

**Interfaces that stay explicit.** Cyclic `render` (03.7) calls the check
itself and keeps it. The check stays an IR operation (`gs_stack_check`), lowered
to nothing where omitted, so the interpreter and simulators keep modelling it.

**Existing gaps found on the way** (findings, not this plan's to change):
`Check::stack` reaches `with Abort` frames (09.3 says it never does); an unwind
skips intermediate `defer` blocks (09.3); a worker overwrites
`gs_main_stack_limit` at startup; `h.run()` without `stack(n)` keeps the
caller's stack in honki, honk0 and honkc alike (11.3 asks for the target's).

## 6. Order of work

1. Text and pipeline: L1 `--dump-after`, VCode and allocated-VCode text (x64),
   be/opt pipelines as data with per-pass verify and a validator for every
   step; L2 state printed or retired.
2. Stacks: runtime-made native stacks with guard, headroom and probes; check
   omission only where 09.3 allows; x64 data stacks registered.
3. regalloc2 port, with critical-edge splitting and ra::Out/ra::check adapted,
   judged by icount and time per benchmark; ra::check on a64.
4. Split be/opt's multi-rewrite passes (combine first); a bce tier or checker.
5. x64 isel on Cranelift's instruction set and rules, then a64.
