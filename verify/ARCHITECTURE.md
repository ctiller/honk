# `honkc` against `honki`: what holds, and what does not

Targets §5.3: a compiled program's outcome and output trace are ones `honki`
gives the same program. This file says how far that is established.

## 1. Status

| Configuration | Agreement with `honki` | Why |
|---|---|---|
| `--backend honki` (`build`, `run`) | by construction, for the runs `honki` defines | the executable is `honki` (§2) |
| every lowering backend (C, `be/ir`, x64, a64, spv), every `-O`, either `--trust` | **not verified** | tested, and checked for known bug classes (§3) |

`--trust=verified` keeps unverified rewrite passes from running (targets
§5.3). It says nothing about lowering and code generation: no proof here
covers a lowering backend.

## 2. `--backend honki`: agreement by construction

`honkc build --backend honki p.honk` checks `p` with `honkc`, for its
diagnostics, then has the reference runtime (`honkc/reference/`) write the
executable: the runtime's own bytes, then the answers the file system gave
`honki`'s loader for `p` (the bundle). The runtime is the `honki` library,
compiled, and a driver holding no semantics. Started, it gives `honki`'s
loader the bundle; the verdict, outcome, output trace and exit status are
what `honki::load` and `honki::run` return. `honkc`'s lowering, passes and
backends take no part, so a change to `honki` changes these executables
with no change to `honkc`.

What such an executable is:

* A run on the empty tape (targets §5.5), with the host stack budget and
  fuel 2^62. Output is written when the run ends; standard input and the
  environment are empty; clocks and the seed are the tape's defaults.
* `Fs` and `Process`, which `honki` does not define yet, stop the run
  (`not defined by honki yet`, status 2). Threads and a program's own
  `extern fn` are outside `honki` (targets §5.1).
* A program `honki` rejects or does not define is refused when built.
* Interpreted: about 10^6 loop iterations a second.

What it rests on, none of it proved:

* The compile of the `honki` library and the driver by `honkc`'s C backend
  and the host C compiler. That is one program, tested by the gate's
  witnesses (§4) and by `honki test`; it is not verified.
* The driver and bundle code (`honkc/reference/`).
* `honki` itself, which is the specification.

## 3. The lowering backends: evidence, none of it a proof of correctness

| Evidence | What it is | What it is not |
|---|---|---|
| Helper lemmas (`verify/proofs/*.honk`, `bv_decide`) | universal facts about small real functions: `hval`'s integer rules, x64 encodings, frame layout, cores of `ra::check` and the validators | nothing about lowering statements, calls, returns, `defer`, handlers or memory |
| Per-compilation validators (`be/lower/validate*`, `x64::validate_plain_isel`, `ra::check`, `x64::validate_plain_emit`) | run on every x64 build at `-O0` or `--trust=verified`; reject known bug classes (a missing check, a wrong opcode, a bad allocation, wrong bytes) | no soundness proof against the code; `validate_plain_lower` checks no control flow |
| Lean files (`verify/lean/`) | theorems about models written by hand, each step's simulation a hypothesis | not connected to `honkc`'s code or to `honki`; `honkic` (targets §5.1) does not exist |
| `--verify-cert` | a record that the validators reported no error | not a certificate of refinement |
| Differential tests (`verify/fuzz_diff.py`, `verify/test_layers.honk`, the acceptance suite) | backends compared with `honki` on programs | finite |

An earlier version of this file said `-O0` refinement was proved. It was
not: three `-O0` miscompiles in `be/lower/nlr.honk` and `catch_thunk.honk`
(a `return` that a `defer`'s abort cancels) passed every validator and the
gate, and `honki`'s run-time rules changed five times with no proof
changing.

What the proof modules can see of `honki`, measured from their imports by
`verify/honki_binding.py` (the gate fails if this block is not its output):

<!-- honki-binding:begin -->
```text
proof modules: 10
honki files in their import closure: 3 of 241
  honki/demand/token.honk
  honki/run/float.honk
  honki/run/value.honk
honki names they mention: 15
  htok::Kind
  hval::CK_CONVERT
  hval::CK_DIVIDE
  hval::CK_INDEX
  hval::CK_NONE
  hval::CK_OVERFLOW
  hval::T_I64
  hval::T_U64
  hval::fits
  hval::is_signed
  hval::neg_bit
  hval::norm
  hval::shl
  hval::shr
  hval::width
interpreter files (namespace hrun) in their import closure: 0 of 27
interpreter names they mention: 0
```
<!-- honki-binding:end -->

## 4. Gate (`verify/proofs/gate.sh`)

1. **`honki` binding.** The block above is regenerated and compared.
2. **`honki`-mutation rule.** What claims to follow `honki` must change when
   `honki` is broken. A mutation of a function the lemmas name
   (`hval::fits`, `hval::norm`) must fail a proof module. A mutation of the
   interpreter must change a reference executable's output; that it fails
   no proof module is what the binding block says, and the gate prints it.
3. **Reference executable.** The runtime is built from the tree. Witness
   cases built with `--backend honki` and run from another directory must
   print their oracle, among them the cancelled-`return` cases the lowering
   backends got wrong; a program using `Fs` must stop with status 2.
4. **Pass-mutation rule**, for the helper lemmas and validators: a mutation
   of the function a lemma or self-test names must fail it.
5. No `outcome_refines` hypothesis, no `runtime_check()` in a proof module,
   no proof module importing another; every obligation `proved`.
6. The prover's negative tests; the Lean files compile with no `sorry` or
   `axiom`; `machine/x64/evidence/gate.sh`; `verify/test_layers.honk`.

## 5. Toward a verified compiler

* `honki` answering `Stdio`, `Fs`, `Env` and `Process` from the tape
  (targets §5.5), with a tape and an output sink its caller supplies, would
  let a reference executable read input and write output as it runs. That
  changes `honki/` and needs review.
* Specializing the runtime to its program (targets §5.3's aim), each step
  justified against `honki`'s code.
* `honkic`, so that a proof is about `honki`'s code and not a model of it.
