# `honkc` against `honki`: what holds, and what does not

Targets §5.3: a compiled program's outcome and output trace are ones `honki`
gives the same program. This file says how far that is established.

## 1. Status

| Configuration | Agreement with `honki` | Why |
|---|---|---|
| `--trust=verified` (`build`'s default) | nothing is built or run | no pass that lowers a program is verified, so the command is refused (tools §7.1) |
| `--trust=unverified`: every lowering backend (C, `be/ir`, x64, a64, spv), every `-O` | **not verified** | tested, and checked for known bug classes (§3) |
| `--trust=unverified --backend honki` (`build`, `run`) | by construction, for the runs `honki` defines | the executable is `honki` (§2); an oracle, not compiled code, so not verified either |

`--trust=verified` means verified passes that emit machine code proved to
match `honki` (tools §7.1). It is hard: what those passes do not cover is
refused, never built by an unverified pass under the verified name. Today
they cover nothing: no proof here covers a lowering backend.

## 2. `--backend honki`: agreement by construction

`honkc build --trust=unverified --backend honki p.honk` checks `p` with
`honkc`, for its
diagnostics, then has the reference runtime (`honkc/reference/`) write the
executable: the runtime's own bytes, then the answers the file system gave
`honki`'s loader for `p` (the bundle). The runtime is the `honki` library,
compiled, and a driver holding no semantics. Started, it gives `honki`'s
loader the bundle. The verdict is what `honki::load` returns; the outcome
and exit status are what `honki::run_under` returns for the run under the
runtime's `Host` handler (`honkc/reference/host.honk`); and the output is
each write as `honki` asks that handler for it, not a trace printed at the
end. `honkc`'s lowering, passes and backends take no part, so a change to
`honki` changes these executables with no change to `honkc`.

What such an executable is:

* `honki`'s run of the program with the platform as its host: what the run
  asks of `honki`'s `Host` capability (targets §5.1), `honkc/reference/host.honk`
  answers from the platform, member for member. Standard input and output,
  files, the environment, processes and the clocks are the platform's;
  output is written as the run goes. The tape is empty and fuel is 2^62.
  A program asks the host through the capabilities alone: `honki`'s `os`
  text asks by names holding `$`, which no program's text can spell.
* Threads and a program's own `extern fn` are outside `honki` (targets
  §5.1). A program `honki`'s checker rejects, or finds it does not define,
  is refused when built; a run that reaches what `honki` does not define
  stops there, saying so on standard error, with status 2.
* Interpreted: about 10^6 loop iterations a second.

`verify/reference_suite.py` runs the acceptance suite's ok cases this way
and compares with `honki test`: a case `honki` passes must pass.

What it rests on, none of it proved:

* The compile of the `honki` library and the runtime's driver by `honkc`'s
  C backend and the host C compiler. That is one program, tested by the
  gate's witnesses (§4), `verify/reference_suite.py` and `honki test`; it
  is not verified.
* The driver, bundle and host code (`honkc/reference/`), and the platform.
* `honki` itself, which is the specification.

## 3. The lowering backends: evidence, none of it a proof of correctness

| Evidence | What it is | What it is not |
|---|---|---|
| Helper lemmas (`verify/proofs/*.honk`, `bv_decide`) | universal facts about small real functions: `hval`'s integer rules, x64 encodings, frame layout, cores of `ra::check` and the validators | nothing about lowering statements, calls, returns, `defer`, handlers or memory |
| Per-compilation validators (`be/lower/validate*`, `x64::validate_plain_isel`, `ra::check`, `x64::validate_plain_emit`) | run on every x64 build at `-O0`; reject known bug classes (a missing check, a wrong opcode, a bad allocation, wrong bytes) | no soundness proof against the code; `validate_plain_lower` checks no control flow |
| Lean files (`verify/lean/`) | theorems about models written by hand, each step's simulation a hypothesis | not connected to `honkc`'s code or to `honki` |
| Lean over the code (`verify/proved/`, by `honkic`, targets §5.1) | one `x64m::step` of what the x64 encoder writes for a register move, a constant into a register, a store, a load, and `add`, `sub` and `cmp` between registers does what the instruction should, on every machine that has those bytes at its `rip` ([THEOREMS](proved/THEOREMS.md)); the real functions, checked by Lean's kernel | five functions of the encoder, one instruction at a time; no pass, no function's code |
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
honki files in their import closure: 3 of 412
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
interpreter files (namespace hrun) in their import closure: 0 of 34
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
   backends got wrong. The cases of `verify/reference` (standard input,
   files, the environment, a process, the clocks, arguments, the status)
   must print their expected text as reference executables and from the C
   backend, and output must reach the host before the run ends. A program
   spelling a `$` name, or declaring a host extern's C name itself, must
   write no file, and must write one once that confinement is mutated away.
4. **Pass-mutation rule**, for the helper lemmas and validators: a mutation
   of the function a lemma or self-test names must fail it.
5. No `outcome_refines` hypothesis, no `runtime_check()` in a proof module,
   no proof module importing another; every obligation `proved`.
6. The prover's negative tests; the Lean files compile with no `sorry` or
   `axiom`; `machine/x64/evidence/gate.sh`; `verify/test_layers.honk`.

## 5. Toward a verified compiler

The goal, where the work stands and what is next: [ROADMAP.md](ROADMAP.md).
