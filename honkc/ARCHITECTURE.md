# honkc: theory of operation (draft for review)

What honkc's layers are, what each one guarantees, how each is inspected, and
how passes are built. It governs the compiler's internals only; the language
and its observable behaviour are the design docs' (`docs/design/`), and every
representation here is honkc's own (targets §5.3).

## 1. Principles

1. **Every layer has a syntax.** Each representation can be printed, and the
   ones passes run on can be parsed back: a pass's input and output are files
   a person can read, diff and snapshot. Print then parse is the identity
   (modulo comments), and a golden test is a `.in` file, a pass list and an
   `.out` file.
2. **Every layer has a verifier and an oracle.** A verifier states the layer's
   invariants and checks them after every pass. An oracle gives the layer a
   meaning that can be executed: an interpreter or simulator, or a
   differential run against the layer below.
3. **Passes are micro-passes.** A pass does one kind of rewrite, has a
   one-paragraph statement (when it applies, what it produces, why that is
   equal) and a validator that re-derives that statement from before and
   after. Large transformations are pipelines of small ones, never one large
   pass with many cases.
4. **Pipelines are data.** The pass order is a printable list
   (`fold,simplify,dce,...`), the same list the golden tests and the driver
   use. `--print-after=<pass>` (or all) dumps the layer's text after any
   pass, so a regression bisects to a pass and a file.
5. **Shaped for porting.** The middle and back ends follow Cranelift's
   representations closely enough that its lowering rules, peepholes and
   regalloc2 port as algorithms rather than as inspiration (§4).

## 2. The layers

| Layer | Representation | Text today | Text to add | Verifier | Oracle |
|---|---|---|---|---|---|
| L0 Surface | core pool tree after load/resolve | `honkc dump` (Honk source) | golden dumps | resolve | the Honk parser (round trip) |
| L1 Elaborated | core tree after erase, le, tc: live FnSpecs, types, rights, roots | none | **elaborated Honk** (below) | tc's invariants, made checkable | honk0/honki on the same program |
| L2 Middle IR | be/ir: CLIF-like SSA, block params, facts with tiers | print + parse, round-trips | pass-level goldens for all passes | `be/ir/verify` | `be/ir/interp` (fact-checking) |
| L3 Machine IR | VCode (MInst + ra::Func operands) | a64 print only (testdata) | **VCode text, print + parse, x64 and a64** | a VCode verifier (new) | isel_check differential; a64 sim |
| L4 Allocated | VCode + ra::Out (locations, edits) | none | **allocated VCode text** | `ra::check` (exists) | ra test_exec; native run |
| L5 Code | bytes + relocations + objects | objdump goldens | (as is) | encoders vs objdump | native run |

**L1 elaborated Honk.** One function per live spec, monomorphic, with every
binding's type and rights written, every call naming its spec
(`s12_find(...)`), effects lowered (handler copies named), implicit
conversions and checks written as calls (`check_index(i, n)`), and the
facts and plans attached as annotations. It is printable Honk-like text:
first print-only with golden snapshots per tc/le/opt stage; later parseable
into the core pool so the tree passes (honkc/opt, bce) get the same
golden-test form as be/opt.

**Where the middle end lives.** Today two optimizers coexist: tree passes
(`honkc/opt`, `honkc/bce`, unvalidated) and IR passes (`be/opt`, each
validated). The theory: **L1 is for language-level facts, L2 for
optimization.** The tree keeps what needs the language (bce's length
reasoning, ownership- and root-based plans), and hands its conclusions down
as facts on L2 values and instructions, the one channel be/opt reads.
`honkc/opt`'s folding, inlining, TRE and loop shaping move to L2 passes over
time, which retires a second unvalidated optimizer. The semantic plans
(metadata, stride, pool origin, aggregate pack) become facts or annotations
lowered with the code, not side tables that lowering consults.

## 3. Passes

A pass is a file pair `pass.honk` and a validator, registered with a name,
the layer it runs on, its pre-conditions (layer invariants it needs beyond
the verifier's), and its statement. The pass manager runs
`verify -> pass -> validate -> verify` and, on request, prints. be/opt
already follows this shape, but several of its passes are large multi-case
rewrites (promote 735 lines, guards 606, vec 574, combine 547). Those split
into micro-passes, e.g. promote into find-word, shape-check, insert-param,
rewrite-accesses and place-exit-stores, each with its own validator.

Goldens: `be/testdata/<layer>/<case>.{in,passes,out}`. Every bug fixed in a
pass adds the smallest case that showed it, cut from `--print-after`
output.

## 4. The back end, shaped for porting

- **L2 = CLIF.** be/ir is already CLIF's data model and syntax, minus
  calling conventions and memory flags. Keep it that way; add what porting
  needs (memory flags, CLIF's `trapnz` forms), and nothing CLIF lacks
  except facts.
- **Lowering L2 to L3 as rules.** x64 and a64 isel become tables of
  pattern to MInst rules in the shape of Cranelift's ISLE lowering
  (`lower.isle`), ported rule by rule, with the VCode text form making each
  rule's output snapshot-testable.
- **L3 operand model = regalloc2's.** ra::Func already uses regalloc2's
  operand kinds (Use/Def/EarlyDef; Reg/Any/Stack/Fixed/Reuse) and block-param
  edges. The allocator rework is a port of regalloc2's allocator (live
  ranges merged into bundles, backtracking with splitting, a spill-slot
  allocator, move insertion and redundant-move elimination), behind the same
  `ra::check` checker. The measured case for it: lru executes 225
  instructions per operation where Goose's C executes 84, and 75 of them are
  spills, reloads and moves the current linear scan leaves.
- **Peepholes and the mid-end.** Cranelift's egraph mid-end rules
  (`opts/*.isle`) port as L2 micro-passes with validators.

## 5. Stacks: guard pages for every stack

Every stack is a mapped region with a guard page, and overflow is detected
by the fault, not by checks:

- the **main program** runs on a runtime-mapped native stack of its budget
  (8 MiB, or `stack(n)`), not the OS stack;
- each **worker** gets a mapped stack of its budget (`pthread_attr_setstack`);
- **`stack(n)`** programs and `h.run()` switch to theirs (Linux does this
  today; macOS and others gain it);
- **data stacks** already have guard gaps; the x64 backend's are registered
  with the fault handler so a hit reports status 70 rather than a raw
  SIGSEGV.

The SIGSEGV/SIGBUS handler (on a per-thread alternate stack) maps a fault to
the stack it hit. A native-stack guard hit becomes `Check::stack` at that
point: it unwinds by `siglongjmp` to the innermost catch frame (a
`with Check { effect stack() ... }` handler, which by `ensures false` cannot
resume) or a contained worker's frame, else reports
`native call stack overflow` and exits 70, as today. A data-stack guard
hit stays catastrophic (§9.3). The explicit `gs_stack_check` before calls
into recursive cycles, its inline `StackCheck`, and its no-inline rule all
go: §9.3 already lets the guard fault make the check.

## 6. Order of work

1. Text forms: VCode and allocated-VCode print and parse (x64), elaborated
   Honk print, the pass manager's `--print-after`, layer goldens.
2. Guard-page stacks; remove explicit stack checks.
3. regalloc2 port behind `ra::check`, measured per benchmark with the
   instruction counter (`icount`, a ptrace single-stepper: instructions per
   operation, and stack and move instructions separately).
4. Micro-pass split of the large be/opt passes; facts in place of semantic
   side tables.
5. ISLE-shaped isel rules for x64, then a64.
