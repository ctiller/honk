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

No pass is proved. One theorem is proved about a pass's function. On
`main`:

* `verify/proved/` ([README](proved/README.md)): Lean theorems over
  honkic's Lean of the real functions. `Proofs.mov_rr_moves`: for every
  integer width, register pair and machine state, what `x64::mov_rr`
  writes, run by one `x64m::step`, moves the register and changes nothing
  else. The machine holds that instruction alone. `bash
  verify/proved/gate.sh` (4 minutes) checks it, compares the Lean
  encoder's bytes with the Honk's for all 1024 moves, and requires seven
  mutations to fail (four miscompiles in `x64_enc.honk`, a wrong model, a
  mistranslating honkic, a weaker statement).
* How it is proved: Lean's kernel runs the encoder, decoder and executor
  on the known bytes and carries the unknown state along (`kernel_rfl`).
  `simp` does not get through `x64m::decode` (2,000,000 steps, no end).
* `honkic/` (Python) writes Honk as Lean 4: all of `machine/x64` (5,366
  lines reproducing the 90 recorded hardware runs, `bash honkic/gate.sh`),
  or what named functions reach (`--root`), skipping declarations it
  cannot read unless needed. It reads no capabilities, generics, enum
  payloads, recursion or overloads: not `honki`'s or the passes' code yet.
* `verify/proofs/`: bit-vector lemmas on scalar helpers and runs of real
  passes on fixed programs, by honkc's prover, which cannot reason about
  state passed by reference. No whole-pass theorem.
* The `-O0` validators (`be/lower/validate*`, `validate_plain_isel`,
  `ra::check`, `validate_plain_emit`) run and have no soundness proof.
* `--backend honki` builds a reference executable (`honki` plus the
  program, the platform its host): an oracle, checked by
  `verify/reference_gate.sh`.
* `--trust=verified` is still soft on `main`: it only keeps optional
  passes from running.
* `verify/lean/` holds hand-written models, connected to no code.

In flight, on `origin`:

| Branch | What | State |
|---|---|---|
| `token-search` | `honki` took a nested function's effect row for its body when judging completion (fixed, with a case); its narrowing defects (unsorted tokens, holes unread, spelling) as cases, baseline entries and a finding. Three reviews declined wider fixes that read more tokens without resolving names | being reworked; needs the land gate and a fresh review |
| `hard-verified` | `--trust=verified` checks the program and refuses to build, run or test; tools §7.1, targets §5.3, stages §6.3, tools §7.6; tooling says `--trust=unverified -O0` | land gate yes, `verify/proofs/gate.sh` passes; needs rebasing and review |

## Next, in order

1. **Land `hard-verified`** (rebase on `main` after `token-search`).
2. **An instruction inside a function's code.** The kernel can run the
   decoder only on known bytes, and `x64m::decode` reads them through the
   machine, so a theorem about a machine whose code is not all known
   needs decoding to depend on the fetched bytes alone. Make
   `machine/x64` fetch the instruction's bytes into a window (those of
   the next 15 that are mapped, executable and written) and decode the
   window with no machine in hand; a byte the decoder needs beyond the
   window is read as today (a fault, or a draw and another turn), so no
   run changes. Gates: `machine/x64/evidence/gate.sh`, `honkic/gate.sh`,
   `verify/proofs/gate.sh`. Then prove once that the window of a machine
   whose code holds bytes `b` at `rip` starts with `b`, and restate
   `mov_rr_moves` for any such machine.
3. **Each `-O0` instruction family** the same way, against the VCode
   interpreter's step (`honkc/be/x64/vcode_interp.honk`): honkic needs
   enum payloads (`Mem`) for the memory forms; displacements and
   immediates stay unknown bytes, joined by bit-vector lemmas; memory
   reads and writes are stated through `x64m::read_mem` and `write_mem`,
   with lemmas about those proved once over a layout.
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

Each step lands with its gate (`verify/proved/gate.sh` for Lean): breaking
the real pass must make its validator reject or its proof fail, and
breaking `honki` must fail the proof. No theorem may take a layer's refinement as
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
  (17 minutes with the suite); `bash verify/proofs/gate.sh` (30 minutes);
  `bash honkic/gate.sh` and `bash verify/proved/gate.sh` (Lean 4.33 on
  `PATH` or in `~/.elan/bin`).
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
