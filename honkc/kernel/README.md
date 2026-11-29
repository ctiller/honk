# honkc's native Lean kernel checker

The self-hosted kernel checker of design §4.3 and §6.2: honkc checks a proof
artifact itself, in Honk, without `honkic` or Lean. It is part of the trusted
base (§5.4), so it follows Lean 4's own kernel (`src/kernel/` of Lean
v4.34.1) rule for rule, in Lean's order; where it cannot, it rejects, never
accepts.

* Demand: [`honkc/demand/kernel.honk`](../demand/kernel.honk).
* Command (hidden, not in `honkc help`):
  `honkc kernel-check [-v] [--program <file.honk>] [--stdlib <dir>] [--fuel <n>] <export.ndjson>`
  prints `FAIL <name>: <why>` for each rejected declaration (`-v`: `ok
  <name>` for the accepted ones too), then a summary line; it exits 1 if
  any declaration was rejected, 2 for a bad command line or a file that
  cannot be read or is no export. `honkc kernel-check --agree <manifest>`
  runs the agreement harness (below). Those two need the honki library,
  which honkc's own binary does not link (below): they are the
  `kernel-check` of `main.honk`, a program of its own (`honk0 build
  --release honkc/kernel/main.honk -o build/kernel-check`), which takes the
  same arguments.
* Tests: `honk0 run honkc/kernel/test.honk` (or `honkc run`), from the
  repository root: the fixtures in `testdata/`, and Lean's whole `Init` when
  the first program argument names an export of it
  (`honkc run honkc/kernel/test.honk -- <init export>`).

## Two pipelines over one artifact

1. **Lean pipeline.** `honkic` translates the `honki` library and the program
   into Lean; Lean elaborates the obligations' proofs and its kernel checks
   them; `lean4export` writes the checked environment as an export file.
2. **Native pipeline** (this directory). honkc reads the same export file and
   checks every declaration with its own kernel. For Honk's semantics it uses
   the `honki` library directly (below), where the Lean pipeline unfolds
   `honkic`'s translation.

The oracle for the kernel logic is Lean itself: every declaration Lean's
kernel accepted must be accepted (all 58170 of Lean's `Init` are), and
tampered declarations must be rejected by both kernels (`testdata/`).
Agreement between the pipelines is measured over the acceptance suite's
proof cases (below); each disagreement is written as a finding in
`docs/findings/`. A proof that the two agree comes later.

## The artifact: Lean 4's export format

The artifact is lean4export's NDJSON format, version 3.1.0
(`format_ndjson.md` in lean4export). We use lean4export at commit `076e8e5`
(github.com/leanprover/lean4export, "chore: bump toolchain to v4.34.0"),
built with its `lean-toolchain` set to `leanprover/lean4:v4.34.1`; it is not
committed. Build it under `target/lean4export/src` with `lake build` and
export with `lake env .lake/build/bin/lean4export <Module> [-- <names>] >
out.ndjson` (Lean is under `/srv/ci/elan`).

The file is a `meta` line, then one JSON object per line: names (`in`),
levels (`il`), expressions (`ie`), each numbered and referring only to
earlier numbers, so the file is a DAG with sharing; and declarations, each
after what it uses: `axiom`, `def`, `thm`, `opaque`, `quot`, and
`inductive` (a mutual group's types, constructors, and recursors together).
`mdata` is dropped on reading: it never affects checking. A malformed line
or a reference to an undefined id rejects the whole file.

`load.honk` interns everything into one hash-consed node arena
(`state.honk`): names, levels, level lists, expressions, string and natural
number literals. Expressions are hash-consed **modulo binder names and binder
info**, which Lean's kernel never consults, so alpha-equivalent terms are one
node and Lean's structural equality is a comparison of ids. A declaration's
check makes nodes, caches and local variables of its own; all are dropped
after it (newest nodes first, so the hash table is restored exactly), and
what stays in the environment is only what the file states and the check
accepted. A rejected declaration is not added, so one that uses it is
rejected too, as unknown.

## Scope

Everything Lean's kernel does when it adds a declaration (`environment.cpp`,
`type_checker.cpp`, `inductive.cpp`, `quot.cpp`, `level.cpp`):

* **Levels** (`level.honk`): `zero`, `succ`, `max`, `imax`, `param`;
  Lean's simplifying `mk_max`/`mk_imax`, instantiation, normalization,
  equivalence, `is_geq`, `is_not_zero`, undefined and duplicate universe
  parameters.
* **Instantiation** (`expr.honk`): `instantiate`, `instantiate_rev`,
  `abstract`, lifting and lowering loose bound variables, universe
  parameters, `cheap_beta_reduce`, `mk_binding` (dead `let`s dropped), each
  with a per-operation memo so DAG-shared terms stay linear.
* **Type inference** (`infer.honk`): `infer_type_core` in both modes
  (checking and infer-only, each cached): constants (level count, unsafe
  and partial ones under the declaration's safety), lambdas, Pis, lets,
  applications (`eagerReduce`), projections with their Prop restrictions,
  literals (Lean's numeral size limit).
* **WHNF** (`whnf.honk`): beta, delta (definitions and theorems), zeta
  (`let`s and let-bound locals), iota (recursor rules, K-like reduction,
  structure eta for the major premise), projections, quotients
  (`Quot.lift`, `Quot.ind`), Nat literal operations on big naturals
  (`nat.honk`: `add`, `sub`, `mul`, `div`, `mod`, `gcd`, `beq`, `ble`,
  `land`, `lor`, `xor`, `shiftLeft`, `shiftRight`, `pow`, `succ`, with Lean's
  size and argument limits), and String literals (UTF-8 decoded into
  `String.ofList` of `Char.ofNat` literals).
* **Definitional equality** (`defeq.honk`): `is_def_eq_core` in Lean's
  order: quick checks with the success cache, `Bool.true` by evaluation,
  proof irrelevance, lazy delta reduction by reducibility hints (the
  same-head argument shortcut with its failure cache, projection
  applications first), Nat offsets, projections, eta, structure eta, String
  literal expansion, unit-like types.
* **Inductive types** (`ind_types.honk`, `ind_rec.honk`,
  `ind_nested.honk`): uniform occurrences, the `_nested` prefix, parameters
  and universes of a mutual group, constructor types, field universes,
  strict positivity, `isRec` and `isReflexive`, the elimination level, the
  K-target, the recursors' names (checked after the types and
  constructors are declared, as `declare_recursors` does), and the
  recursors: the kernel generates each recursor's type and
  rules itself (`mk_rec_infos`, `declare_recursors`, `mk_rec_rules`), and the
  file's item must equal what it computed, constant by constant and flag by
  flag (binder names aside). Nested inductives go through Lean's auxiliary
  mutual declaration (`_nested.I_k`) and are restored as Lean restores them
  (recursors `<main>.rec_k`), the nested applications `I Ds` checked after.
  The generated recursors are declared and re-checked as Lean's
  `check_recursors` does: each type checks, and each computation rule
  preserves types.
  The check works on temporary constants the kernel computes; the file's
  constants enter the environment only once equal to them.
* **Quotients** (`check.honk`): `Eq` checked as `quot.cpp` does, and each
  of the four quotient constants' name, universe parameters and type must
  be Lean's. Quotients reduce only once all four are in the environment as
  quotient constants (Lean adds them together), and only by those.
* **Declarations** (`check.honk`): names declared once, axioms, definitions
  (an unsafe one may use itself), theorems (whose type must be a
  proposition), opaques, each value's type definitionally equal to the
  declared type.

Not done: `Lean.reduceBool` and `Lean.reduceNat` (native code, outside any
kernel we can check) do not reduce, so `native_decide` proofs are rejected;
unsafe or partial **mutual** definitions (Lean's `add_mutual`; lean4export
leaves unsafe and partial declarations out unless asked) are checked one by
one, so a member using a later one is rejected; the re-checks of restored
nested constructors and recursors that Lean's source calls unnecessary are
skipped, and the nested `I Ds` are checked in the environment with the
auxiliary constructors, not the restored one (so honkc may reject an `I
Ds` mentioning a declared constructor that Lean accepts); `mdata` is
dropped on reading, so a structural check Lean fails on `mdata` (an `Eq`
type wrapped in it) passes here, without consequence for soundness; a
string literal that is not valid UTF-8 rejects the file (Lean decodes its
bad bytes one by one); Lean's heartbeat and recursion limits are honkc's
stack check.

## Results against Lean

* Lean's `Init` (v4.34.1, `lean4export Init`, 347 MB, 6.1 M expressions):
  all 58170 declarations accepted, none rejected. Under `honk0 run`: 140 s,
  1.3 GB; built natively (`build/kernel-check`): 34 s, 1.3 GB.
* `testdata/pos.ndjson`: one or more declarations per feature above
  (`testdata/lean/KFix/Pos.lean`) with what they use, 605 declarations,
  all accepted.
* `testdata/neg.ndjson`: 12 tampered declarations
  (`testdata/lean/KFix/Neg.lean`): each was first given to Lean's kernel,
  which rejected it (`testdata/lean/lean_rejects.txt`), then added unchecked
  (`debug.skipKernelTC`) so lean4export writes exactly that declaration.
  honkc's kernel rejects each, for Lean's reason: a wrong proof, a value of
  the wrong type, a theorem of a non-proposition, an undefined and a
  duplicated universe parameter, a wrong universe level count, a loose bound
  variable, an invalid projection, a false fact about big naturals, string
  literals and a quotient, and a large elimination out of `Or`.
* `testdata/tamper.ndjson` (`testdata/lean/gen_neg.py`): four inductive
  declarations Lean's kernel rejects (non-positive, a field too big, a
  non-uniform parameter, a constructor named as the type's recursor; Lean
  checks inductives even unchecked, so the script writes the same
  declarations), four tampered copies of accepted ones whose data Lean
  never takes from outside (a recursor rule's right-hand side, `isRec`, a
  constructor's field count, a recursor's K flag), and `Quot.lift` made a
  plain axiom, so that a proof by quotient reduction must fail. All nine
  are rejected, and everything using them as unknown. The last two came
  from a review of this kernel against Lean's source (both were accepted
  before).

`testdata/lean/gen.sh` regenerates the fixtures.

## `honki` as the semantics

The design gives `honki` as Honk's semantics (§5, §5.1) and has `honkc` use
the library "for proof checks"; the library "depends on no compiler". No
dependency rule forbids honkc importing it, and it imports it as honki's
driver does (`import honki from "../honki";` in the root file).
`honki_sem.honk` is a handler of the kernel's `Sem` capability over a
program the library loaded.

honkc's own binary does not link it, for want of memory, not of a rule:
`honk0 build --release honkc/main.honk` with honki linked peaked at
10.8 GB in honk0 and was killed by the 13 GB cap that `build/gate2.sh`
gives the honkc0 build (kernel only: 7.5 GB, 938 s). So honkc's
`kernel-check` takes its program checker as a function argument (`cmd.honk`
`kernel_check_with`): honkc passes one that refuses `--program` and
`--agree`, and `main.honk` passes `honki_sem.honk`'s. Linking it into honkc
is a small change to `cli.honk` and `main.honk` once the gate's budget allows.

A **closed term naming a Honk function reduces by evaluating it with
`honki`** on its concrete values, within fuel, where the Lean pipeline
unfolds `honkic`'s translation instead. With `--program <file.honk>`, the
constants `Honk.fn.<f>` of the artifact denote the program's function `f`:
in WHNF and in lazy delta reduction (before unfolding), `Honk.fn.<f> a1 ...
an` with every `ai` closed and reducing to a literal of the parameter's kind
(a `Nat` literal for an unsigned integer, `Int.ofNat n` or `Int.negSucc n`
for a signed one, `Bool.true`/`Bool.false` for `bool`) reduces to the
literal of its result when `honki::call` on those literals ends normally
within `--fuel` (default 1000000); any other outcome leaves the term to
Lean's rules. An obligation is a theorem about such terms (`Honk.ob.<p>`).
The constants' types are checked as any declaration's.

Shown on `tests/proofs/ordinary_return_ok.honk` (`verified(proven) proof
values() conditional(1) == 7 && conditional(0) == 0`): with `--program`,
honkc proves `Honk.ob.values` by two honki calls of `conditional`; with
`conditional` changed to return 8, the same artifact's `values` is rejected,
so the verdict is honki's, not the Lean translation's.

## Agreement harness

`honkc kernel-check --agree testdata/agree/cases.txt`: each line names a
proof case's artifact, its program, and the Lean pipeline's verdicts (Lean's
log of the declarations it rejected); the native pipeline checks the
artifact with honki as the semantics, and the two must reject the same
declarations. A disagreement is printed as `DISAGREE ...` and is to be
written up in `docs/findings/`. Until `honkic` translates programs, the one
case (`ordinary_return_ok`) is written by hand in
`testdata/lean/KFix/Agree.lean`, with a false obligation (`Honk.ob.wrong`)
both pipelines reject. Current result: 1 case, agreement.
