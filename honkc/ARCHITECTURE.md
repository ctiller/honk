# honkc: theory of operation

Accepted by Craig 2026-11-28 after four falsification rounds.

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
| L2 IR | be/ir: CLIF-like SSA (deviations below) with facts | print and parse, round trip tested | `be/ir/verify`, after lowering and after the whole be/opt pipeline | `be/ir/interp`: asserts range/known/instruction facts (not Invariant) and the no-store half of ReadOnly/ReadNone; not WillReturn, NoUnwind, ArgMem, NoAlias, ParamReadOnly |
| L3 Machine | VCode: MInst + ra::Func | a64 print only, in testdata | `ra::verify` (the ra::Func half) | none local: isel_check (x64, its own modules) and the a64 sim test L2 to L5 end to end |
| L4 Allocated | VCode + ra::Out | none | `ra::check` (x64 only; a64 is unchecked) | ra's test_exec on its own cases |
| L5 Code | bytes, relocations, objects | objdump goldens | x64 encoders vs objdump, a64 vs llvm-mc and llvm-objdump | native run; a64 simulator |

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

The printer is front/l1_text.honk, reached by `honkc check
--dump-after=<stage>` (stage_dump.honk; parse/resolve, erase, le, tc, pr,
opt, bce, with honk0's names accepted too). Before tc it prints d0's text;
from tc on it prints the specs (after opt only live ones), leaving out the
prelude's and the standard library's, as d0 does. What d0 does not show is
added as `/* */` comments: the called spec (`-> f#1`), dispatch cases,
parameter rights and roots, `nobc`/`countdown`/`sum_red`, and lowered
handlers.

**L1 invariants** (unverified; each is something be/lower or cg assumes,
where a violation aborts, reports `unsupported`, or quietly emits wrong code):

1. *no-proof-nodes* (after erase): no ProofBy, AssertStmt, ContractStmt,
   CalcStmt or RevealStmt is left in a body. be/lower has no case for them
   (be/lower/expr.honk:326, stmt.honk:152). In cg, AssertStmt goes from
   cg_any to cg_stmt and back again (cg_nodes_expr.honk:730,
   cg_nodes_stmt.honk:724).
2. *no-with* (after le): every WithExpr has been lowered to a Block
   (le/le_lower2.honk:396). The only declaration statement either consumer
   accepts is FnDecl (be/lower/stmt.honk:277, cg_nodes_stmt.honk:699).
3. *no-const-for* (after tc): ConstFor has been expanded
   (tc/tc_expansion.honk), since neither consumer has a case for it
   (cg_nodes_expr.honk:431).
4. *no-fun-val-statement* (after tc): a FunVal or SelfRef is not a
   statement or value of a live body. A function value's body is called
   through `CallInfo.fv_body` (cg_nodes_stmt.honk:718).
5. *typed* (after tc): every node a consumer emits has `expr_type >= 0`,
   and that type is not Generic or Unresolved (be/lower/types.honk:146,190;
   cg_construct_stores.honk:394). cg's `ct()` has no case for Generic
   (cg_types_ct_size.honk:48), so a Generic type would compile without an
   error. cg_frames_collect.honk:111 skips Generic-typed nodes, so the rule
   holds only for nodes that are emitted.
6. *call-resolved* (after tc): every Call has a `call_info`. Its target is
   taken in this order: `builtin`, else `fv_body`, else `dispatch`, else
   `spec_`, which must then be a valid spec (be/lower/call.honk:45,451; cg
   indexes it unchecked at cg_calls.honk:193). Its arguments match the
   callee's parameters, with defaults filled in (be/lower/call.honk:86).
7. *live-closed* (after opt, and still after bce): `live` means something
   only after opt's reach (opt/opt_mod.honk:73,271). Each spec named by a
   live body is itself live with a body, or is extern: a spec called
   directly, a dispatch case, a fmt spec, or a global initializer's callee
   (be/lower/call.honk:77, disp.honk:149, lower.honk:418; cg's
   `spec_info_index` is unchecked, cg_calls.honk:351).
8. *names-bound* (after tc, kept by opt): every Ident has `vdef >= 0`. That
   VarDef is a global or a binding made earlier in the same spec
   (be/lower/place.honk:74,128; cg_frames_scopes.honk:247). A VarDecl's
   `defs_of` has one VarDef per name, and both consumers read only those
   VarDefs (be/lower/vars.honk:256, cg_nodes_stmt.honk:413).
9. *returns-targeted* (after tc): each Return's `target_of` is the spec's
   function or an enclosing InlineBlock's `sf`. If it is neither, the
   return is non-local and `target_spec_of >= 0` (be/lower/stmt.honk:534,
   nlr.honk:182; cg_nodes_stmt.honk:632). A `become` is a Return whose ns
   is `#become` and whose single value is a Call, or which has no value
   (stmt.honk:283, cg_tail_hops.honk:118).
10. *jumps-enclosed* (always): a Break or Continue is inside a loop of the
    same lowered body (be/lower/stmt.honk:581; cg indexes `cscopes()`
    unchecked, cg_nodes_stmt.honk:676). A Defer is inside a scope
    (cg_frames_scopes.honk:71,86).
11. *inline-blocks* (after opt): InlineBlock exists only from opt on, and tc
    rejects it (tc/tc_nodes_ops.honk:478). Its `sf` and `spec_` are valid
    (cg_nodes_stmt.honk:253, be/lower/stmt.honk:52).
12. *for-annotated* (after tc): every ForLoop has `iter_kind_of` set
    (tc/tc_flow_loops.honk:370). The default value, 0, means a range loop,
    so an unset kind is silently lowered as one (be/lower/stmt.honk:320,
    cg_nodes_for.honk:40).
13. *marks-placed* (after bce, and after opt for loop marks):
    - `nobc` is set only by bce, and only on these nodes:
      - Binary `+ - *` and Unary `-` (bce_nodes_mark_expr.honk:486,508)
      - AsCast, Index and SliceExpr (bce_judge_cond.honk:64,125,176)
      - `+=`/`-=` and IncDec (bce_nodes_decl.honk:450,553)
      - the builtins push, append, format, pop and pop_n
        (bce_nodes_call.honk:335)

      Each mark holds only for the node's current subtree. No pass rewrites
      the tree after bce, and one that does must clear or recompute the
      marks. be/lower reads `nobc` and turns it into a fact
      (be/lower/facts.honk).
    - `countdown` (on While) and `sum_red` (on ForLoop) come from opt's loop
      shaping (opt/opt_loops.honk:236,565). Only cg reads them.
14. *clones-disjoint* (after tc, kept by opt): no node and no VarDef is
    shared between two live bodies. The consumers key on node ids:
    `expr_type`, `call_info` and the marks on the node; the `defs_of`,
    `target_of` and `iter_kind_of` columns (core/core_ast_nodes.honk:112);
    cg's emission index (cg_node_emission.honk:7). cg also keys spelled
    names by VarDef (cg_frames_scopes.honk:227).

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

- **every pass separately named.** split_slot, sfwd, tailsink, dead_slots,
  fold_select, plain, zero_guard and select_uses run under a registered host
  pass (skipping the host skips them) but cannot be named alone; pass_status
  reports every registered pass Validated unconditionally.
- **goldens for every pass.** lockstep, split_slot, tailsink, dead_slots,
  zero_guard, select_uses, fold_select and sfwd are not in the golden runner
  (sfwd has an 11-case component suite the runner does not recurse into;
  zero_guard, select_uses and fold_select have unit tests).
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

### Design note: facts, producers, one checker, consumers (draft, not yet built)

Today bce, the prover and the evidence rule each derive and consume facts in their own structures, and a fact's
justification is implicit in the code that made it (the ref model, closure checks and with-copies each found
unsound corners because nothing re-checks a fact). The redesign separates three roles.

**Fact.** A proposition over a program point (a linear relation, a range, a nonnegativity, a length relation),
with a *derivation*: the rule that made it and the facts (premises) it rests on. A fact never changes; the set of
facts only grows.

**Producers** add facts: interval/induction (dominating compares, loop counters), the ref and field model,
return-range summaries, contracts (`requires` at entry, `ensures` after calls), loop invariants, and checked user
proofs. They run to a fixpoint and may read each other's facts.

**One checker** admits a fact only when its derivation checks: the rule exists, its side conditions hold, and every
premise is already admitted. The checker is small and the only trusted part; producers may be wrong.

**Consumers** only look facts up: check removal (bce), narrowing, the evidence rule (an obligation with no `by`),
and lowering facts to be/ir.

**The automation contract.** A closed, versioned list of rules the compiler guarantees to apply (draft v1: facts
from dominating comparisons; loop-counter bounds of `for` and of `while` with a monotone counter; `len >= 0`;
constant folding; `requires` at entry and `ensures` after calls; checked user proofs as premises). Each rule is a
producer the checker verifies. Every fact carries a *tier*: `contract` when its whole derivation uses contract
rules and user proofs only, `extra` otherwise. Legality consults only `contract` facts: an obligation with no `by`,
or a user proof step that leans on automation, holds only if a `contract` fact proves it; otherwise the build
fails, whatever else the compiler knows. `extra` facts serve optimization only (checks under `runtime_check`,
be/opt). So whether a program builds is the same across implementations and honkc versions (the contract only
grows). The contract is a honkc document, kept here, separate from the language spec.

**Both directions.** (1) A checked user proof (invariant, `requires`/`ensures`, `assert`, lemma) enters as a fact
with derivation "user proof at <site>", tier `contract`, usable by any producer. (2) A user proof relies on
automation by restating the proposition (a ghost `assert P`, a `by` step); the checker looks P up among admitted
`contract` facts at that point. Restating, not naming: names would make fact identities part of the language.

**Well-foundedness.** A derivation is a DAG: a fact may cite only facts admitted before it, so no cycle can form.
A user proof that cites automation is admitted after the facts it cites, and a producer that uses the user proof
comes after that; iteration is in rounds (all producers, then the checker admits in a fixed order: program point,
then rule id, then premises' ids), to a fixpoint, which exists because facts only grow over a finite proposition
space per point (a round bound turns divergence into "not proved"). Determinism: admission order is a total order
on (point, rule, premise ids), not on producer timing; a verdict depends only on the admitted `contract` set.

**Migration.** Step 1: the current bce runs as one producer whose closed checks are emitted as facts with
derivation "bce" (tier `extra`) and pass through the checker's well-formedness check; consumers read only facts.
Later steps split it into rules and move rules into the contract one at a time, each with probes.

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

## 4a. Whole-program context

honkc compiles the whole program, so per-function compilation leaves speed
on the table at every call. Craig (2026-11-28): honk-to-honk calls on x64
should use "facts known to select, and customize per call"; "it may be our
register allocator needs to work across functions; it may also be that a
context pass or two is necessary at the back or middle ends to propagate
whole program facts more successfully: stack roots/tips, active capabilities
(though I suspect capabilities and effects are better evicted before the
middle end)".

- **Effects and capabilities leave before L2.** le lowers handlers to
  control flow (§4b) and data; what reaches L2 is ordinary IR. Any capability fact a pass needs is
  turned into a value or a fact on the tree first, not carried as an effect.
- **Context passes at L2.** Interprocedural passes run over the call graph in
  callee-first SCC order (be/opt/callorder.honk), each computing a per-function
  summary from its callees' and propagating it to call sites as facts:
  which data stacks a function reads, pushes or pops (stack roots and tips),
  memory effects (ArgMem, ReadNone), registers clobbered, and what the
  function needs of its arguments. Recursive SCCs take a fixpoint or a
  conservative summary. Each is a pass with a validator re-deriving its
  summaries from the callees' (§1.3).
- **Calling convention per call.** Direct honk-to-honk calls on x64 use a
  convention chosen per callee: argument and result registers where the
  callee's allocation wants them, clobber sets from its summary (callers keep
  values live in registers it does not touch), no alignment padding where no
  SysV call follows, and data-stack tops kept in registers across honk calls
  where the summaries allow. Craig: "/ {Foreign} says exactly where external
  calls can be reached": a function without the `ext` bit (its row lacks
  Foreign and Thread and it calls no `/ {}` extern, honkc/le/EFFECTS.md
  §3.8) reaches no external code, so its whole call subtree may use the honk
  convention (the bit is recorded by le before rows are erased). SysV stays wherever the
  convention is seen:
  exports, the C runtime and libc, indirect calls (or one honk convention per
  signature), returns_twice and fault paths. Tail calls follow the callee's.
- **Allocation across functions.** Clobber summaries and per-callee
  conventions make allocation interprocedural in effect (callees allocated
  first, callers allocating against their summaries); whether a true
  cross-function allocator beats that is measured, not assumed.

## 4b. Effects lowered as control flow

Craig (2026-11-28): Honk's effects are not best modelled as unwinds, but as
"a cfg known at lowering time". Handlers are lexically scoped and installed
statically (§10.2), so where an effect operation goes and where each `unwind`
lands are known when le runs. Today honkc lowers `with Check`/`with Abort`
to setjmp catch frames (gs_catch_push/gs_catch_throw) because FnSpec has no
handler context in its key; this section replaces that.

- **An effect operation is a call to its known handler body** (or the body
  inlined), with known successors: resume continues after the operation;
  `unwind v` goes to the `with` region's exit block. Within one function
  (after inlining) that is a branch to a join block.
- **Across functions, calls have several successors.** Each function is
  specialized per handler context (the context is part of the FnSpec key); a
  specialization that can leave through a region's exit has a matching extra
  exit, and its call sites read `call f(args) -> [normal: B(r), exit_k:
  B_k(v)]` (LLVM's `invoke`, Cranelift's `try_call` shape). L2 gains that
  multi-successor call; verifier and interpreter follow.
- **The backend picks the encoding** of an extra exit: a return to an
  alternate address (no cost on the normal path), a flag tested after the
  call, or a jump table at the call site; measured.
- **`defer` blocks are code on those edges,** so they run on every exit
  (findings: unwind-skips-defers is fixed by construction).
- **Stack overflow is a successor of a cycle call.** The guard fault at a
  callee's entry probe (§5) resumes at that call's overflow successor: the
  handler emulates a return to it, never jumping into a frame.
- **Runtime C failures** return an error code generated code branches on.
- **Retired:** gs_catch_push/gs_catch_throw, catch frames, returns_twice in
  generated code.
- **Handler specialization is monomorphization** (Craig, 2026-11-28: "always
  intended to be a monomorphization, I'm not too worried about code size"):
  the handler context is one more FnSpec dimension, like type arguments.
- **Open:** indirect
  calls and function values whose context is not static (a per-signature
  context parameter, or a spec question if the text does not settle it);
  contained workers and `run`'s handlers as entry-level exit edges.

## 5. Native stacks and guard pages

Scope: native code on hosted operating systems (x64 and the C backend on
Linux first). The interpreter and SPIR-V keep explicit checks; the a64
simulator, where all a64 code runs, models a 1 MiB guard and reports overflow
itself.

**What exists.** On Linux, `stack(n)` programs run on a runtime-made mapping:
one guard page, a 128 KiB headroom, then the budget (gs_on_stack); the limit
the explicit check compares with sits at the headroom's top. Windows uses a
fiber with an OS guard; other POSIX systems do not switch stacks. The main
program runs on the OS stack (Linux leaves a 1 MiB guard gap) and workers on
glibc default stacks (one guard page). A native-stack fault reports
`native call stack overflow` and exits 70, as Windows' vectored handler does.
The host's Ubuntu gcc 15 enables `-fstack-clash-protection` by default (upstream gcc does not), so C output
and the runtime are probed; on aarch64 gcc assumes a 64 KiB guard, more than
gs_on_stack maps. x64 data stacks are sized from `GS_STACK_RESERVE` with the C path's gaps,
registered with the fault handler (an overrun reports and exits 70, as on C),
and fills are bulk-checked (step 2a, done).

**Step 2a: protection, sound on its own.**

- x64 data stacks sized from `stack_reserve`/`GS_STACK_RESERVE`, gaps equal to
  the C path's, a bulk-growth check as cg's, and the regions registered with
  the fault handler (with what `gs_regions` needs); acceptance:
  tests/runtime/stack_reserve_pages.honk and bulk_default_overflow.honk on x64.
- Guards at least as large as the probe distance below (stack kinds whose OS
  guard is smaller get a runtime guard); gcc's stack-clash flag passed
  explicitly, its guard-size parameter matching the smallest guard any C code
  runs on (glibc worker stacks: one page); tcc keeps today's risk.
- The worker start-order fix (findings: worker-overwrites-main-stack-limit).

The main program and workers keep OS stacks until the budget for programs
without `stack(n)` is settled with honki (findings: run-default-stack-budget);
runtime-made worker stacks would also need joined workers (a detached
thread's stack cannot be unmapped at a known point).

**Step 2b: the guard fault invokes Check::stack.** Craig (2026-11-28,
findings: check-stack-omission): catching the overflow signal is enough for
check invocation, in constrained, detectable circumstances; and "if the check
can be invoked via a guard page being hit then that may be the
implementation". The probe is therefore the check's implementation, not an
omission, so the spec's omission rules (09.3 vs 03.3, 07.8) do not gate it.
The circumstance:

- **Layout.** A runtime-made native stack is, from the top: the budget n, then
  the headroom H (at least today's 128 KiB, for runtime and library code; glibc
  allocas reach 64 KiB), then a guard at least as large as the largest frame a
  single probe covers. gs_on_stack is remapped so; its separate 128 KiB
  headroom becomes H, so generated frames get exactly n, as the explicit limit
  gives today.
- **Only cycle members probe.** Check::stack is a call re-entering a recursive
  cycle (09.3, 07.8; honki raises it nowhere else). A function in a recursive
  cycle begins, at its true entry (before any frameless block, which can
  store), with one load at `sp - (frame + H)`; frames larger than the guard
  probe page by page. Those probe addresses go in a per-object table. A
  function in no cycle has no such probe (only stack-clash page probes for a
  frame larger than the guard, not in the table) and, as today, runs into H.
- **A fault at a table probe is a cycle call that does not fit,** with nothing
  of the callee run and the caller at the call boundary, where 09.3 places the
  check. The handler, on the thread's alternate stack, requires the stack
  pointer to be in a registered native stack, unblocks SIGSEGV/SIGBUS (catch
  frames use `_setjmp`, which keeps the mask), and raises Check::stack the way
  `gs_stack_check_fail` does: through gs_catch_throw's route (gs_onst_longjmp
  unwinding each gs_on_stack switch and its limit, gs_ncatch reset) to the
  innermost frame that handles Check::stack, skipping `with Abort` frames
  (findings: check-stack-reaches-abort). Once effects are control flow
  (§4b), this becomes: the handler emulates a return from the probing callee
  to the calling site's overflow successor.
- **Any other fault ends the process,** as today.
- **Cost.** A load at each cycle member's entry replaces a compare and branch
  before each call that re-enters a cycle; the load touches memory H below the
  stack pointer. Measured with icount and time on the recursive and the
  call-heavy benchmarks before the explicit check goes.

With that, the explicit check goes in native x64 code whose object registers a
probe table and runs on runtime-made stacks: cycle calls and cyclic `render`
alike. One body serves every caller, so the choice is per object: an object
with C exports keeps explicit checks everywhere (exports run on host threads,
whose checks are inert today), unless export wrappers switch to a runtime-made
stack. The C backend, which has no probe table, and Windows keep explicit
checks; the a64 simulator gets the same probe delivery under 2b. The check
is an IR operation (`stack_check`, no operands or results: the interpreter's
host serves it, x64 makes it inline or a call of gs_stack_check, a64 a call,
SPIR-V nothing), so the interpreter keeps modelling it; on native x64 it
lowers to nothing and stops being an inlining barrier (self-inlining already
copies it).

**Spec gaps today, unchanged by this plan.** A contained worker that overflows
outside a cycle-call check ends the whole process, though 11.2 says it is
contained (2b contains the probe case). Check::stack reaches `with Abort`
frames (findings: check-stack-reaches-abort; 2b's jump skips them). An unwind
skips intermediate `defer` blocks (findings: unwind-skips-defers).

## 6. Order of work

1. **Text, registry, pipelines.** `stack_check` as a printed IR operation
   (done); L1 spec-body printer with `--dump-after` and
   its invariant list; be/opt passes each separately named (split_slot, sfwd,
   tailsink, dead_slots, fold_select, plain, zero_guard and select_uses run
   only under a host pass today) and in the golden runner, a validator for
   drop_unreachable, pipelines as data, per-pass verify; L2 state printed or
   retired.
2. **Stacks.** 2a, then 2b (§5), the a64 simulator's probe delivery with it.
   The probe and its table live in emission and are rewritten when step 5
   replaces x64 isel; that cost is accepted to get stack checks off the call
   path now.
3. **Machine IR.** Decide adoption of Cranelift's x64 instruction set
   (honkc/be/MACHINE.md); ra::check on a64 first, then the regalloc2 port
   (step 4) ahead of the rest of step 3 (MACHINE.md §7); VCode and
   allocated-VCode text, printed and parsed.
4. **Allocator.** Critical edges split, regalloc2 port behind an adapted
   ra::check, judged by icount and time per benchmark.
5. **Instruction selection.** Port the lowering rules for the adopted set,
   then a64.
6. **be/opt structure.** combine split; a bce tier or checker.
7. **Effects as control flow (§4b).** Handler context in the FnSpec key and
   le specialization (monomorphization); the multi-successor call in L2
   (text, verifier, interpreter); be/lower and backend exit encodings;
   defers on exit edges; catch frames retired; then 2b's overflow edge.
