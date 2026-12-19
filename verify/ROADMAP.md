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

No pass is proved. Five functions of one pass have theorems: the x64
encoder's register move, constant into a register, store, load, and
`add`, `sub` and `cmp` between registers, each run by the machine model.
On `main`:

* `verify/proved/` ([README](proved/README.md),
  [THEOREMS](proved/THEOREMS.md)): Lean theorems over honkic's Lean of
  the real functions. `Proofs.mov_rr_moves`: for every integer width,
  register pair and machine that takes a step and has at its `rip` what
  `x64::mov_rr` writes, one `x64m::step` moves the register and changes
  nothing else. `Proofs.mov_ri_sets`: the same for a constant, in each
  form `x64::mov_ri` chooses. `Proofs.mov_mr_stores`,
  `mov_rm_loads`: the same for the store `mov [b + disp], r` and the load
  `mov r, [b + disp]` with any displacement the encoder takes: one step
  writes the register through `x64m::write_mem`, or reads it through
  `x64m::read_mem`; `mov_mr_writes`, `mov_rm_reads`: down to the bytes
  of a laid-out machine's memory. `Proofs.alu_rr_steps`: `add`, `sub` and
  `cmp` of two registers, with all six flags as the model computes them.
  `Proofs.step_decoded`: a step of any machine executes what the window
  at its `rip` decodes to.
  `Proofs.codeAt_of_region`: that window starts with the bytes an
  executable region of a laid-out machine holds there. `bash
  verify/proved/gate.sh` (90 minutes, one mutation at a time) checks
  them, compares the Lean encoders' bytes with the Honk's on 29,184
  operand choices, and requires 34 mutations to fail at the proof each
  names (15
  miscompiles in the encoder, 14 wrong models, 2 mistranslating honkics,
  3 wrong statements).
* How it is proved: Lean's kernel runs the encoder, decoder and executor
  on the known bytes and carries the unknown machine along
  (`kernel_rfl`); `x64m::decode_window` reads a window of bytes and no
  machine, so that it can. `simp` does not get through the decoder
  (2,000,000 steps, no end).
* `honkic/` writes Honk as Lean 4: all of `machine/x64` (5,366
  lines reproducing the 90 recorded hardware runs, `bash honkic/gate.sh`),
  or what named functions reach (`--root`), skipping declarations it
  cannot read unless needed. It reads enums with payloads (`x64::Mem`)
  and a function that calls itself (`x64::mov_ri`, a recursion on a
  depth), but no capabilities, generics, mutual recursion or overloads:
  not `honki`'s or the passes' code yet.
* `verify/proofs/`: bit-vector lemmas on scalar helpers and runs of real
  passes on fixed programs, by honkc's prover, which cannot reason about
  state passed by reference. No whole-pass theorem.
* The `-O0` validators (`be/lower/validate*`, `validate_plain_isel`,
  `ra::check`, `validate_plain_emit`) run and have no soundness proof.
* `--backend honki` builds a reference executable (`honki` plus the
  program, the platform its host): an oracle, checked by
  `verify/reference_gate.sh`.
* `--trust=verified` is hard (tools §7.1; `honkc/driver/stage_build.honk`
  `unproved`): `build` and `run` under it check the program and refuse,
  `test` refuses at once, the reference backend included, and
  `verify/reference_gate.sh` checks that nine verified command lines
  build, write and run nothing. What builds says `--trust=unverified`; the
  stage chain adds `-O0`. Open, in `docs/findings/`:
  `lower-under-verified-trust.md`, `verified-refusal-and-sorry-count.md`,
  `build-default-trust-no-case.md`.
* `verify/lean/` holds hand-written models, connected to no code.

Nothing is in flight on `origin`.

## Next, in order

1. **The code of a loaded program.** The instruction theorems ask that
   the machine's window at `rip` start with the instruction (`CodeAt`).
   `Proofs.codeAt_of_region` (`verify/proved/Window.lean`, `Layout.lean`)
   gets that from the machine's layout: its regions lie within its memory
   (`Laid`), and the first region covering the instruction's addresses is
   executable and holds its bytes, written. Next: that the machine
   `x64m::init_machine` makes is such a machine, with the program's bytes
   in its code region at `CODE_BASE` (its stack loop writes 4096 bytes, so
   state it over `map_region`, not by running). `Mem.lean` has what
   `x64m::read_mem` and `write_mem` do on a laid-out machine, and
   `StoreLoad.lean` the store and load down to memory (`mov_mr_writes`,
   `mov_rm_reads`). Next on memory: a value read back after it was
   written (the place of byte `k` is the place of byte 0 plus `k`, by
   `bv_omega`; a byte read back is the one written, by
   `Array.getElem_setIfInBounds`; the bytes of a value joined give the
   value at widths 1, 2, 4 and 8).
2. **Each `-O0` instruction family** the same way, against the VCode
   interpreter's step (`honkc/be/x64/vcode_interp.honk`).
   `verify/proved/MovMem.lean` is the pattern for an operand that is not
   known, and `Disp.lean` joins the decoder's displacement to the
   encoder's. `AluRR.lean` is the pattern where the model consults the machine
   (give the machine with the field set, as `quiet`). `MovImm.lean` is the pattern for a
   function that calls itself and for an immediate. Next: the other
   `Mem` forms (`Index`, `Scaled`), the ALU forms with memory and
   immediates, the logic operations and shifts (they leave flags
   undefined, which the model draws from its tape: state them following
   the draw, or prove the drawn flag is not read before it is written),
   a specification of the flags apart from the model's words, `lea`,
   pushes and pops, jumps and calls.
3. **A function's code**: labels, fixups, frames, calls, traps, so that
   `validate_plain_emit` accepting implies the bytes simulate the
   allocated VCode.
4. **`ra::check` sound**, then **`validate_plain_isel` sound**, each
   against the interpreters it sits between.
5. **Lowering to `be/ir`** from the program as `honki`'s checker
   elaborates it, rule for rule from `honki/run`: integers, locals,
   `if`/`while`, calls and returns first; then arrays and slices, effects
   and handlers, `defer` and unwinding, generics, floats.
6. **Composition**, and `--trust=verified` building exactly what the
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
  them as if sorted, and narrowing matches names by spelling
  (`docs/findings/honki-narrowing-rebinds-by-token.md`,
  `docs/findings/honki-sole-local-token-search.md`); the fix is to judge
  nodes and resolve names, with the finding's four shapes as cases.
* `honkc/land/land.py` counts a new case `honki` fails as worse even when
  `tests/baseline/honki.txt` lists it, where `docs/rules/testing.md` has a
  defect recorded as a case and a baseline entry: until the owner settles
  which holds, such a defect is recorded as a finding.
* `honkc build --trust=unverified -O1 honkc/main.honk -o x.c` writes an
  empty file and exits 0. Stages build at `-O0`.
* From `-O1` the C backend fails on
  `tests/effects/funval_check_handled_at_passer_ok.honk`; under the soft
  flag `cgate.py`'s three levels compiled the same C.
* `honki` cannot check honkc's or its own source (demands), so it cannot
  yet interpret itself.
