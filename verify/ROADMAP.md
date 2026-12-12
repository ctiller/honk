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
* `honkic` does not exist. Lean 4 is installed; `verify/lean/` holds
  hand-written models, connected to no code.

In flight, on `origin`:

| Branch | What | State |
|---|---|---|
| `token-search` | `honki` kept an optional narrowed that a loop rebinds, when interpolated literals lay before the function or the rebinding was written in a hole; four cases, and a finding for `sole_local` | land gate yes; in review |
| `hard-verified` | `--trust=verified` checks the program and refuses to build, run or test; tools §7.1, targets §5.3, stages §6.3, tools §7.6; tooling says `--trust=unverified -O0` | acceptance suite and fixed point as `main`; needs the land gate, then review |

## Next, in order

1. **Land `hard-verified`** (rebase on `main` after `token-search`).
2. **`honkic` v0**: the Honk of `machine/x64` and of the encoder
   (`honkc/be/x64/x64_enc.honk`) as Lean 4 definitions: state passed and
   returned, checked arithmetic as an error result, loops by fuel. It is
   trusted (targets §5.4), so check it: the Lean must reproduce the
   observed results of `machine/x64/evidence/` (each case there is a
   closed `x64m::run(code, init, tape, fuel) == observed`).
3. **First theorem**: for every register pair and state, the bytes
   `x64::mov_rr` writes, run by one `x64m` step, move the register and
   change nothing else. Then each `-O0` instruction family against the
   VCode interpreter's step (`honkc/be/x64/vcode_interp.honk`).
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
  interpolation hole. Use `first_tok` (`honki/check/tokfind.honk`, on
  `token-search`); `sole_local` still searches as if sorted
  (`docs/findings/honki-sole-local-token-search.md`, same branch).
* `honkc build --trust=unverified -O1 honkc/main.honk -o x.c` writes an
  empty file and exits 0. Stages build at `-O0`.
* From `-O1` the C backend fails on
  `tests/effects/funval_check_handled_at_passer_ok.honk`; under the soft
  flag `cgate.py`'s three levels compiled the same C.
* `honki` cannot check honkc's or its own source (demands), so it cannot
  yet interpret itself.
