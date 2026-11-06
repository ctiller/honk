# 6. Compilers and Stages

## 6.1 `honk0` (Rust bootstrap compiler)

`crates/honk0` compiles the language needed to run the acceptance suite
under `--admit` and to build `honkc` (using `chumsky`, `miette`, and other
Rust crates as appropriate):

1. **`lexer` and `parser`**: parse core language, capability declarations and
   handlers, and proof syntax.
2. **`resolve`**: resolve imports, namespaces, and type names.
3. **`erase_proofs`**: erase ghost declarations (`spec fn`, `proof`),
   demands, and proof blocks (`by { ... }`).
4. **`typecheck`**: monomorphic specialization, reference roots, static
   writability, shrink rules, and row checking.
5. **`lower_effects`**: lower `effect`, `handler`, `with`, and
   continuations AST-to-AST into core AST constructs (direct calls,
   `return from`, and state-machine frame structs).
6. **`optimize` and `bce`**: inlining, constant folding, loop
   optimizations, and static bounds-check elimination.
7. **`codegen` and `jit`**: emit C99 and either execute in-process via
   `libtcc` (`--jit`) or compile via the native C99 toolchain.

## 6.2 `honkc` (self-hosted compiler)

`honkc/` is written in Honk and implements the complete language:

* Full front end, static reference/writability/shrink checker, and
  AST-to-AST capability lowerer.
* `ExecFn` representation, `fn_model`, verified library rewrites, and
  `lower(p, target)`.
* Built-in proof automation (simplification, congruence closure, `omega`,
  `bv_decide`) and DAG-shared Lean kernel proof export.
* Self-hosted Lean kernel checker.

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
