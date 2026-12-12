# Roadmap: honkc's x86 output proved against honki

Whoever lands a step updates this file in the same change. It says where
the work stands and what to do next; [ARCHITECTURE.md](ARCHITECTURE.md)
says what holds today, and git says why things changed.

## The goal

For every program `honki` accepts, every input and every tape: the bytes
`honkc build --trust=verified` writes, run on the x86-64 machine model
(`machine/x64`), have the outcome and output trace `honki::run` gives the
program (targets §5.3's correspondence and its exceptions).

Owner's direction (2026-12-12):

* `--trust=verified` means verified passes that emit x86 code proved to
  match `honki`. A bundled interpreter is not that.
* It is hard: until the proofs cover a program, a verified build of it is
  refused, never built by unproved passes under the verified name.
* The logic is `honkic` and Lean (targets §5.1, §5.4).
* `honki` asks the host through its `Host` capability (landed).

Open with the owner: whether honkc's checker and `honki`'s are merged. The
proposal on the table: the verified path starts from the program as
`honki`'s checker elaborates it, so no second checker has to be proved
equal; honkc's checker goes once `honki`'s defines all honkc compiles
(demands, threads, `lower`, a program's own externs).

## Where it stands (2026-12-12)

Nothing is proved about any pass. On `main`:

* `verify/proofs/`: bit-vector lemmas on scalar helpers and runs of real
  passes on fixed programs. No whole-pass theorem.
* The `-O0` validators (`be/lower/validate*`, `validate_plain_isel`,
  `ra::check`, `validate_plain_emit`) run and have no soundness proof.
* `--backend honki` builds a reference executable (`honki` plus the
  program, the platform its host): an oracle, checked by
  `verify/reference_gate.sh`.
* `--trust=verified` is still soft on `main`: it only keeps optional
  passes from running.
* honkc's prover cannot reason about state passed by reference. Measured:
  `ensures s[d] == old(s[r])` on a three-line function taking `i64[16]&`
  is not proved; one emitted `mov` run by `x64m::run` is proved for a
  fixed value, not for every value. The model, the interpreters and the
  passes are all written in that style.
* `honkic/` (v0, Python) writes `machine/x64` as Lean 4: 5,366 lines that
  Lean accepts and that reproduce all 90 recorded hardware runs of
  `machine/x64/evidence/` (`bash honkic/gate.sh`, 90 seconds, with a
  tampered observation and three mistranslations that must fail). It
  reads only the subset `machine/x64` is written in: no capabilities,
  generics, enum payloads, recursion or overloads, so not `honki`'s or
  the passes' code yet. No theorem is stated over its output yet.
* `verify/lean/` holds hand-written models, connected to no code.

In flight, on `origin`:

| Branch | What | State |
|---|---|---|
| `token-search` | `honki` took a nested function's effect row for its body when judging completion (fixed, with a case); its narrowing defects (unsorted tokens, holes unread, spelling) as cases, baseline entries and a finding. Three reviews declined wider fixes that read more tokens without resolving names | being reworked; needs the land gate and a fresh review |
| `hard-verified` | `--trust=verified` checks the program and refuses to build, run or test; tools §7.1, targets §5.3, stages §6.3, tools §7.6; tooling says `--trust=unverified -O0` | land gate yes, `verify/proofs/gate.sh` passes; needs rebasing and review |

## Next, in order

1. **Land `hard-verified`** (rebase on `main` after `token-search`).
2. **`honkic` reads the encoder**: `x64::mov_rr` and what it reaches in
   `honkc/be/x64/x64_enc.honk` (`Code`, `Gpr`, `be::Ty`). That needs
   honkic to translate the functions asked for and what they reach,
   skipping declarations it cannot read unless something needs them; then
   enum payloads (`Mem`), for the memory forms. Check it as `machine/x64`
   is checked: the Lean's bytes against the Honk's on generated operands.
3. **First theorem**, in Lean over honkic's output: for every register
   pair and state, the bytes `x64::mov_rr` writes, run by one `x64m` step,
   move the register and change nothing else. Then each `-O0` instruction
   family against the VCode interpreter's step
   (`honkc/be/x64/vcode_interp.honk`). A `while` is a `for` over
   `Honk.whileFuel` turns and a `for` runs over `Honk.irange`: proofs
   unfold those.
4. **A function's code**: labels, fixups, frames, calls, traps, so that
   `validate_plain_emit` accepting implies the bytes simulate the
   allocated VCode.
5. **`ra::check` sound**, then **`validate_plain_isel` sound**, each
   against the interpreters it sits between.
6. **Lowering to `be/ir`** from the program as `honki`'s checker
   elaborates it, rule for rule from `honki/run`: integers, locals,
   `if`/`while`, calls and returns first; then arrays and slices, effects
   and handlers, `defer` and unwinding, generics, floats.
7. **Composition**, and `--trust=verified` building exactly what the
   composed theorem covers.

Each step lands with its gate in `verify/proofs/gate.sh`: breaking the
real pass must make its validator reject or its proof fail, and breaking
`honki` must fail the proof. No theorem may take a layer's refinement as
a hypothesis, and none may restate a pass instead of naming it.

## Working here

* Rules: `docs/rules/`. `honki/`, `tests/`, `docs/design/` and
  `docs/rules/` change only through a fresh, unsteered review
  (`docs/rules/review.md`: its prompt, the repository path and the
  transcript, nothing else); the record goes in the merge commit. A fix
  needs a case that fails without it.
* Gates before landing: `honkc/land/land.py --honkc <built from the tree>
  --base origin/main --base-honkc <built from base>` must end `land: yes`
  (about 10 minutes); `HONKC=<honkc> bash verify/reference_gate.sh`
  (17 minutes with the suite); `bash verify/proofs/gate.sh` (30 minutes).
* Builds: a honkc stage is about 3 minutes and 9 GB; `honki/driver`
  2.5 minutes; `honki test` in 40 shards through `honkc/land/par.py`
  2 minutes.

Known traps:

* `Ast.toks` is runs, not sorted: a file's tokens, then those of each
  interpolation hole. `honki`'s narrowing and `sole_local` still search
  them as if sorted, and narrowing matches names by spelling (findings on
  `token-search`); the fix is to judge nodes and resolve names.
* `honkc build --trust=unverified -O1 honkc/main.honk -o x.c` writes an
  empty file and exits 0. Stages build at `-O0`.
* From `-O1` the C backend fails on
  `tests/effects/funval_check_handled_at_passer_ok.honk`; under the soft
  flag `cgate.py`'s three levels compiled the same C.
* `honki` cannot check honkc's or its own source (demands), so it cannot
  yet interpret itself.
