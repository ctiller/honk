# 6. Compilers and Stages

## 6.1 `honk0` (Rust bootstrap compiler)

`crates/honk0` compiles the language needed to run the acceptance suite
under `--admit` and to build `honkc` (using `chumsky`, `miette`, and other
Rust crates as appropriate):

1. **`lexer` and `parser`**: parse core language, capability declarations and
   handlers, and proof syntax.
2. **`resolve`**: resolve imports, namespaces, and type names.
3. **`erase_proofs`**: erase ghost declarations (`spec fn`, `proof`),
   demands, and proof blocks (`by { ... }`), keeping a `runtime_check()`
   discharge's run-time check (proofs §4.1).
4. **`typecheck`**: monomorphic specialization, reference roots, static
   writability, shrink rules, and row checking.
5. **`lower_effects`**: lower `effect`, `handler`, `with`, and the
   control-body exits AST-to-AST into core AST constructs (direct calls,
   tail calls, and non-local exits).
6. **`optimize` and `bce`**: inlining, constant folding, loop
   optimizations, and static bounds-check elimination.
7. **`codegen` and `jit`**: emit C99 and either execute in-process via
   `libtcc` (`--jit`) or compile via the native C99 toolchain.

## 6.2 `honkc` (self-hosted compiler)

`honkc/` is written in Honk and implements the complete language:

* Full front end, static reference/writability/shrink checker, and
  AST-to-AST capability lowerer.
* Optimization passes and `lower(p)` target backends over `CheckedProgram`
  (targets §5.3, §5.6).
* Built-in proof automation (simplification, congruence closure, `omega`,
  `bv_decide`) and DAG-shared Lean kernel proof export.
* Self-hosted Lean kernel checker.

### Admit mode

`honk0` throws the proof language away (`erase_proofs`, §6.1). `honkc`'s admit
mode (`--admit`) keeps it and treats every proof as `by sorry`: each `by
{ ... }`, `assert P; by`, `calc` step, and `fuzz` discharge is assumed, not
checked, while contracts keep their meaning and are assumed wherever a proof
would establish them (proofs §4). A `runtime_check()` discharge is not a
proof and still checks at run time.

### Build order: demands and evidence before code generation

`honkc` is built with its evidence ahead of its back end, so demands
constrain each pass as it is written (proofs §4.4):

1. **Demands first.** Each pass gets a demand file (its structs, functions,
   and contracts) before its implementation; `honkc check` on the demand
   alone verifies well-typedness.
2. **Front end, then evidence.** The front end comes first, then the evidence
   machinery, then `ExecFn`, lowering, and code generation, written against
   demands that already have evidence. In stage 1 (§6.3), `honk0` builds
   `honkc0` from `honkc/`.
3. **Fuzzing before proof.** The first evidence tier is `fuzz` (proofs §4.4):
   `honkc generate-fuzzers <files>` writes one ordinary admit-mode Honk
   program containing a fuzzer per obligation discharged by `fuzz()` or
   `fuzz(gen)`, and `honk0` builds it; run with a fuzzer's name, the program
   runs that one fuzzer and reports its samples and any counterexample.
   Built-in proof automation and the kernel checker follow and replace
   fuzzing one obligation at a time.
4. **Generator demands during the bootstrap.** A custom generator's
   soundness and retraction demands (`verified(proven)`, proofs §4.4) cannot
   be proved before the prover exists: until it does, `honkc` accepts them at
   `sorry`, counts them in the `check` report, and keeps forbidding `sorry`
   for every other demand.

## 6.3 Stage chain and fixed point

1. **Stage 0 (`honk0`)**: `cargo run --bin honk0 -- test` runs the
   acceptance suite under `--admit`.
2. **Stage 1 (`honkc0`)**: `cargo run --bin honk0 -- build honkc/main.honk -o build/honkc0`
   builds the first `honkc` binary; `build/honkc0 test` runs the full
   acceptance and proof suites.
3. **Stages 2 and 3 (`honkc` fixed point)**:
   `build/honkc0 build --trust=unverified -O0 honkc/main.honk -o build/honkc` and
   `build/honkc build --trust=unverified -O0 honkc/main.honk -o build/honkc_stage3` produce
   byte-identical C99 and DAG-shared proof artifacts, verified by both
   `honkc` and `crates/lean-kernel`.
4. **`honki`**: the binary built from `honki/driver/` by `honkc` runs the
   acceptance suite's ok and rejection cases with the `honki` library
   (targets §5.1), a proof-phase rejection only by its witness
   (testing.md); `honki` emits no C.
