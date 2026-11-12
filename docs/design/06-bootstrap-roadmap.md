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
* Library rewrites and `lower(p, target)` over checked programs (targets
  §5.3).
* Built-in proof automation (simplification, congruence closure, `omega`,
  `bv_decide`) and DAG-shared Lean kernel proof export.
* Self-hosted Lean kernel checker.

### Admit mode

`honk0` throws the proof language away (`erase_proofs`, §6.1). `honkc`'s admit
mode (`--admit`) keeps it and treats every proof as `by sorry`: each `by
{ ... }`, `assert P by`, `calc` step, and `fuzz` discharge is assumed, not
checked, while contracts keep their meaning and are assumed wherever a proof
would establish them (proofs §4). A `runtime_check()` discharge is not a
proof and still checks at run time.

### Demands and evidence

Each `honkc` pass has a demand file (its structs, functions, and contracts;
proofs §4.4), and `honkc check` on the demand alone verifies
well-typedness. `honkc generate-fuzzers <files>` writes one admit-mode Honk
program with a fuzzer per obligation discharged by `fuzz()` or `fuzz(gen)`;
run with a fuzzer's name, it runs that fuzzer and reports its samples and
any counterexample. Obligations take the evidence tiers of proofs §4.4.

## 6.3 Stage chain and fixed point

1. **Stage 0 (`honk0`)**: `cargo run --bin honk0 -- test` runs the
   acceptance suite under `--admit`.
2. **Stage 1 (`honkc0`)**: `cargo run --bin honk0 -- build honkc/main.honk -o build/honkc0`
   builds the first `honkc` binary; `build/honkc0 test` runs the full
   acceptance and proof suites.
3. **Stages 2 and 3 (`honkc` fixed point)**:
   `build/honkc0 build honkc/main.honk -o build/honkc` and
   `build/honkc build honkc/main.honk -o build/honkc_stage3` produce
   byte-identical C99 and DAG-shared proof artifacts, verified by both
   `honkc` and `crates/lean-kernel`.
4. **`honki`**: the reference checker and interpreter (targets §5.1), built
   from `honki/` by `honkc`, run the acceptance suite's ok and rejection
   cases by interpretation, a proof-phase rejection only by its witness
   (testing.md); `honki` emits no C.

## 6.4 Implementation limits

Every compiler supports at least these minimums, and a program beyond a limit
the compiler has is a compile error naming that limit:

| Limit | Minimum |
|---|---|
| nested calls on one call path checked in call-graph order (language §10.1) | 501 |
| data stacks of one program (language §10.3) | 1024 |
| nodes one `const for` expansion generates (language §6.5) | 100,000 |
| iterations a loop body is checked under before its state settles (language §9.2) | 16 |
| rounds of a recursive cycle's return-root fixpoint (language §7.8) | 8 |

No input crashes a compiler: each is compiled or rejected with a diagnostic,
and an internal error is a compiler bug.
