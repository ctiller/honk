# honkc: theory of operation (draft for review, round 3)

What honkc's layers are, what each guarantees, how each is inspected, and how
passes are built. It governs the compiler's internals only: the language and
its observable behaviour are the design docs' (`docs/design/`), and the
reference for that behaviour is honki (05.3). Every representation here is
honkc's own (targets §5.3).

## 1. Principles

1. **Every layer has a syntax.** Each representation can be printed; the ones
   passes run on can also be parsed, so a pass's input and output are files to
   read, diff and snapshot. Where printing loses state a pass reads, that state
   is printed or removed.
2. **Every layer has a verifier, and an oracle where one can exist.** The
   verifier states the layer's invariants and runs after every pass. The oracle
   executes the layer (an interpreter or simulator) or, failing that, the
   layer's output is checked end to end against honki.
3. **Passes are small and validated.** A pass does one kind of rewrite, has a
   one-paragraph statement (when it applies, what it produces, why the result
   is equal) and a validator that re-derives it from before and after.
   Analyses are helpers; a pass is the unit whose before and after are both
   valid programs of its layer.
4. **Pipelines are data.** A pass order is a printable list, the same one the
   driver, `--print-after=<pass>` and the golden tests use, so a regression
   bisects to one pass and one file.
5. **Shaped for porting.** The IR and machine layers follow Cranelift's closely
   enough to port its algorithms, adopting its representations where a port
   needs them (§4).

**L1 is the exception, for now.** The tree (L1) has passes (honkc/opt's honk0
ports, bce) that are neither parseable-input passes nor validated. This plan
gives L1 text and a verifier, not parsing or per-pass validators; those come
only if L1 keeps its optimizing role (§2).

## 2. The layers

| Layer | Representation | Text today | Verifier today | Oracle |
|---|---|---|---|---|
| L0 Surface | core pool tree after load/resolve | `honkc dump` (d0, Honk source; omits prelude and stdlib decls) | none separate (resolve is a pass) | none: dump to parse is not tested |
| L1 Elaborated | the same tree after erase, le, tc, proofs, opt, bce: live FnSpecs (bodies are clones), types, rights, roots, `nobc` | none: d0 (a port of honk0's dump module) prints top-level declarations, not spec bodies | none stated | end to end against honki (honk0 runs the same ported passes, so it is no oracle for opt) |
| L2 IR | be/ir: CLIF-like SSA (deviations below) with facts | print and parse, round trip tested | `be/ir/verify`, after lowering and after the whole be/opt pipeline | `be/ir/interp`: asserts range/known/instruction facts and the no-store half of ReadOnly/ReadNone; not WillReturn, NoUnwind, ArgMem, NoAlias, ParamReadOnly |
| L3 Machine | VCode: MInst + ra::Func | a64 print only, in testdata | `ra::verify` (the ra::Func half) | none local: isel_check (x64, its own modules) and the a64 sim test L2 to L5 end to end |
| L4 Allocated | VCode + ra::Out | none | `ra::check` (x64 only; a64 is unchecked) | ra's test_exec on its own cases |
| L5 Code | bytes, relocations, objects | objdump goldens | encoder tests vs objdump | native run |

**Who reads L1.** be/lower; the C emitter (honkc/cg), which emits C from the
tree and never reaches L2; global evaluation (initializers and proof
evaluation at compile time, after opt and bce); the proof checker and its Lean
export; fuzzer generation and `opt-obligations`. bce runs on the tree after
honkc/opt has inlined and reasons over the inlined bodies. So:

- **honkc/opt's honk0 ports** (fold, inliner, basecase, TRE, reassoc, loop
  shaping; unvalidated) stay on the tree. TRE is how cg makes a self `become` a
  loop; loop shaping's marks (countdown, sum reduction) are read only by cg,
  while its strip-mining is a tree rewrite every consumer sees; the tree
  inliner feeds bce. They could move to L2 only with a C path built on L2 and
  an interprocedural bce, which this plan does not propose. Because global
  evaluation runs their output at compile time, their bugs are observable
  there too.
- **honkc/opt's plan producers** (metadata, stride, global scalar, aggregate
  pack, pool origin, relative null, non-null reference) are lowering
  directives keyed on tree identities ("reuse this producer's slots"), not
  facts about values: L2's facts never change what an instruction does and
  cannot say "this load equals that one". Metadata, stride, global scalar and
  aggregate pack have a separate checker module; relative null, non-null
  reference and pool origin keep plan and check in one file. At the point of
  use be/lower re-runs the same checker; it is a re-check, not an independent
  one. They stay directives.
- **bce's conclusions** reach L2 as facts at tier `proven` by default
  (be/lower facts.honk), while bce itself is unvalidated. Its facts get their
  own tier, or bce a checker, before more is routed through facts.

**L1 text.** A printer that walks live FnSpec bodies (the clones le, tc, opt
and bce rewrite), reusing d0's node printer, with each spec monomorphic and
its types, rights, spec names, lowered handlers and `nobc` marks; hooked after
each stage (`--dump-after`, as honk0 has). Print-only, with golden snapshots.
The L1 verifier is a named list of invariants written with it.

**L2 is CLIF-like, not CLIF.** It differs in text (`call %f` without function
references; `sym_addr` for function and data addresses; `data` and `declare`
lines; no calling conventions, memory flags or source locations) and in ops
(`inarrow` truncates where CLIF's narrows saturate; `reduce_add`;
function-level facts). It has `trapz`/`trapnz`. Policy: keep non-CLIF ops where
Honk needs them, and spell anything CLIF has as CLIF does. Unprinted state that
changes what passes do: the ZeroEq event table (relative-null transport),
`body_generation` (fold_select checks it) and the fact configuration
(`FactCfg`: the trusted tier, whether facts are checked, which inlining then
refuses, and the scratch and restore objects that define ReadOnly). A fact's
`why` is unprinted but only carried, never decided on. Each of these is
printed (FactCfg as module directives) or retired before L2 goldens are
complete.

**L3 and L4 text.** VCode text (MInst plus operand constraints), printed and
parsed, and allocated VCode (locations and edits), for the instruction set
§4 settles. The L3 verifier extends `ra::verify` with MInst-level checks;
`ra::check` also runs on a64. A VCode interpreter would give L3 a local
oracle; until then isel bugs are found end to end.

## 3. Passes and pipelines

be/opt has a validator for most passes and goldens for most
(`be/testdata/opt/<pass>.clif` and `.opt`, `brk_<pass>.clif` break cases).
What it lacks:

- **a pass registry covering every pass.** split_slot, sfwd, tailsink,
  dead_slots, fold_select, zero_guard and select_uses run but are not in the
  24-entry registry, so no `; skip:` or status names them; pass_status reports
  every registered pass Validated unconditionally.
- **goldens for every pass.** lockstep, split_slot, tailsink, dead_slots,
  zero_guard, select_uses and sfwd have no golden or break case.
- **a validator for every rewrite.** drop_unreachable has none. (zero_drop
  only clears ZeroEq events and rewrites nothing.)
- **a data pipeline.** `optimize()` is a hard-coded sequence with conditional
  re-runs (fold_dce after unroll, nowrap, lockstep, ifconv and the mem2reg
  rounds; dce after thread, remat and ifconv; up to four mem2reg rounds;
  zero_guard and select_uses interleaved). Tests select passes with `; skip:`
  lists against it. The pipeline becomes a list with explicit `repeat(...)`
  items, and a test names the passes it runs.
- **per-pass verify.** `ir::verify` runs after lowering and after the whole
  pipeline; it runs after each pass.

Large passes are split where the intermediate states are valid programs: an
analysis becomes a helper, a rewrite stays one pass with one validator.
combine (byte-load trees, and rotates) is two rewrites and becomes two passes.
promote is one rewrite (a header parameter is stale until the accesses are
rewritten and the exit stores placed) and stays one, its analyses moved out.

## 4. The back end, shaped for porting

- **IR.** be/ir stays CLIF-like as above, adding memory flags when a ported
  pass needs them.
- **Instruction selection.** x64 isel decides folding in a use-count pre-pass
  over honkc's own instruction set (about 70 MOps: Alu with an op field,
  SelectIcmp, BrIcmp, BrFlag, MulHi, TrapIf, StackCheck, SIB-scaled loads and
  stores). Porting Cranelift's `lower.isle` rule by rule means adopting its x64
  instruction set and sinkable-load model; the plan is that adoption, decided
  before VCode text is built for it.
- **Register allocation.** ra::Func uses regalloc2's operand kinds
  (Use/Def/EarlyDef; Reg/Any/Stack/Fixed/Reuse) and block-parameter edges, but
  not all of its model: no late uses and two register classes (no vector
  class). ra::Out allows critical edges (an edit block per edge), annotates
  each edit with the value moved (which ra::check verifies) and has
  `param_locs` and `callee_saved`. (Spill-slot size, 8 or 16 bytes, is the x64
  emitter's.) The allocator is replaced by a port of regalloc2's (live ranges
  merged into bundles, backtracking with splitting, spill-slot allocation,
  move insertion and redundant-move elimination), with the operand model
  extended (late uses, a vector class), critical edges split before
  allocation, and ra::Out and ra::check adapted to its output.
- **Measurement.** `bench/icount.c` counts executed instructions by address
  and `bench/icount_kinds.py` splits the count. On lru at 200000 operations
  (commit 8e8c01bec), honk-x64 executes 225.2 instructions per operation in
  its own code where Goose's clang build executes 83.9; of honk's, 21.6 are
  stack stores, 24.5 stack loads and 29.1 register moves, against Goose's 0.4,
  2.3 and 9.2. Allocator work is judged by these counts as well as time.
- **Peepholes.** Cranelift's mid-end rewrite rules port as L2 passes, each with
  a validator.

## 5. Native stacks and guard pages

Scope: the native targets on hosted operating systems (x64 and the C backend
on Linux first). The interpreter, the a64 simulator and SPIR-V keep explicit
checks.

**What exists.** `stack(n)` programs already run on a runtime-made mapping of
guard page, then headroom (128 KiB), then budget (gs_on_stack); the limit the
explicit check compares with sits at the headroom's top. The main program and
workers run on OS-provided stacks with an OS guard. A fault in a native stack
reports `native call stack overflow` and exits 70; Windows' vectored handler
does the same. x64 data stacks have guard gaps the fault handler does not know,
so a hit there is a raw SIGSEGV.

**What the guards protect, step 2 of §6.** These change no check and are sound
whatever the omission question settles:

- every native stack has a guard covering the largest frame that can skip it,
  or larger frames are probed: Cranelift's probestack in x64 and a64 code,
  `-fstack-clash-protection` for C (a C compiler without it, such as tcc,
  keeps today's single guard page and its risk). In-cycle frames of 4 KiB and
  more exist today and can step over a single page;
- the x64 data stacks are registered with the fault handler (status 70);
- the worker start order is fixed so a worker no longer overwrites
  `gs_main_stack_limit` (findings: worker-overwrites-main-stack-limit).

The main program and workers keep OS stacks until the budget question for
programs without `stack(n)` is settled with honki (findings:
run-default-stack-budget); runtime-made worker stacks would also need workers
that are joined (a detached thread gives no point after which its stack can be
unmapped).

**Removing the explicit checks: the guard fault invokes Check::stack.**
Craig (2026-11-28, findings: check-stack-omission): catching the overflow
signal is enough for check invocation, in constrained, detectable
circumstances. The circumstance is a fault in a generated prologue:

- **Prologues probe first.** Every function generated code calls into
  (x64, a64; the C backend through `-fstack-clash-protection` where its frames
  allow) touches the lowest address of its whole frame before it saves a
  register, writes a local or calls anything. A frame larger than the guard
  probes page by page, top down, in the same prologue.
- **A fault there is a call that does not fit.** The fault handler looks the
  faulting PC up in a table of prologue ranges the code generator emits. In a
  prologue, nothing of the callee has run and the caller is at a call
  boundary, exactly where 09.3 places the check: the handler raises
  Check::stack there. It unblocks SIGSEGV/SIGBUS (catch frames use `_setjmp`,
  which keeps the signal mask), records the failure without allocating, and
  jumps to the innermost catch frame that handles Check::stack (a `with Check`
  region, a contained worker's frame or `run`'s handlers), skipping `with Abort`
  frames; with none, it reports `native call stack overflow` and exits 70.
- **Any other fault ends the process,** as today: runtime and library code (a
  held malloc or threads lock, a half-done append) and the middle of a
  generated body are not detectable call boundaries.
- **The headroom.** The budget ends at an upper guard, which only prologue
  probes are meant to hit; below it lies the headroom (for runtime and library
  code running on a nearly full stack), then a lower guard. Generated code that
  does not fit faults at the upper guard and raises Check::stack; runtime code
  called from the last frame that fit runs in the headroom, past the upper
  guard only by a jump the probes never make, and faults only at the lower
  guard, which ends the process. (An upper "guard" a runtime frame may cross is
  a reserved-but-mapped page the handler treats as overflow only for prologue
  PCs; the exact mapping is settled in step 2's design.)

With that, the explicit check goes everywhere generated code runs on a stack
the runtime knows (its prologue table registered, its guards placed): calls
into cycles and cyclic `render` alike. It stays an IR operation (`stack_check`,
printed) so the interpreter and simulators, which have no guard pages, keep
modelling it, and lowers to nothing on the native targets. Windows (vectored
handler, a one-shot guard page) and C exports on host threads keep explicit
checks until each has the same guard, table and handler.

**Spec gaps today, unchanged by this plan.** A contained worker that overflows
outside a cycle-call check (a large non-cyclic frame, runtime code) hits the
guard and ends the whole process, though 11.2 says a contained worker contains
native exhaustion. Check::stack reaches `with Abort` frames (findings:
check-stack-reaches-abort). An unwind skips intermediate `defer` blocks
(findings: unwind-skips-defers).

## 6. Order of work

1. **Text, registry, pipelines.** L1 spec-body printer with `--dump-after` and
   its invariant list; be/opt registry covering every pass, goldens for the
   unregistered ones, a validator for drop_unreachable, pipelines as data,
   per-pass verify; L2 state printed or retired.
2. **Stack protection, then fault-invoked Check::stack.** First, sound on its
   own: x64 data stacks registered, the worker start-order fix, prologue
   probes. Then the prologue table, the guard and headroom layout, the
   handler's non-allocating, mask-unblocking jump to the innermost Check
   frame (skipping Abort frames), and the explicit check lowered to nothing on
   the native targets; acceptance cases for a handled overflow at a cycle call
   and at a non-cyclic deep call.
3. **Allocator.** Operand model extended (late uses, vector class), critical
   edges split, regalloc2 port behind an adapted ra::check, judged by icount
   and time per benchmark; ra::check on a64.
4. **be/opt structure.** combine split; a bce tier or checker.
5. **Instruction selection.** Decide adoption of Cranelift's x64 instruction
   set; VCode and allocated-VCode text for the chosen set; port lowering rules;
   then a64.
