# Coverage status

What the acceptance suite reaches of each compiler's own code
([testing.md "Adequacy"](../rules/testing.md#adequacy)). Measured at
`dea7c627` on Linux x86_64. Neither figure is branch coverage of the
reference code; `honki` is not measured.

## honkc: source sites, 79.7% of branch outcomes

Unit: honk0's source counters (`codegen/coverage.rs`), one site per
statement, function entry and branch outcome: `if`/`while`/`guard` true and
false, `&&`/`||` right side entered and skipped, `for` entered and
exhausted, and each written `match` arm. They do not count arms a
`const for` expands, `loop` exits, or compiler-inserted checks.
Counters go into honk0's C for honkc (stage 1), so sites are honkc source
positions; the workload is `honkc test` with the native backend and an
empty cache. Ghost sites (337) are excluded, and so are the 1,372 sites
(1.0%) whose counter honk0's codegen never emitted: they are unmeasured,
not covered.

| Site kind | Hit / measured |
|---|---|
| branch outcomes | 79.7% (49,238 / 61,752) |
| statements | 86.4% (62,817 / 72,667) |
| function entries | 94.8% (5,344 / 5,640) |
| all | 83.8% (117,399 / 140,059) |

By outcome: true 76.1%, false 81.3%, right side entered 89.0%, skipped
70.5%, loop entered 91.4%, exhausted 91.3%, match arms 75.4%.

| Component | Branch outcomes | Statements |
|---|---|---|
| `tc` | 84.4% of 23,185 | 92.5% of 25,725 |
| `cg` | 86.9% of 10,059 | 94.2% of 13,799 |
| `front` | 75.3% of 6,331 | 82.8% of 7,458 |
| `bce` | 88.2% of 4,552 | 93.9% of 4,816 |
| `proof` | 77.5% of 4,455 | 84.0% of 4,758 |
| `le` | 87.4% of 3,513 | 95.0% of 4,073 |
| `syntax` | 30.2% of 3,319 | 25.5% of 4,115 |
| `driver` | 52.3% of 2,386 | 63.0% of 3,336 |
| `opt` | 85.8% of 2,243 | 94.0% of 2,605 |
| `core` | 85.0% of 1,709 | 93.2% of 1,980 |

`demand` is declarations only and has no runtime sites.

Full branch coverage would need sites for the uncounted decisions above
(and for checks the compiler inserts, if those count) and counters that
survive honk0's specialization and optimization, which today leave the
unemitted sites without one.

## honk0: LLVM branches, 83.3%

Unit: LLVM branch coverage (`-Z coverage-options=branch`, nightly rustc),
one branch per outcome of each `if`/`while` condition, `if let` or
`let … else` pattern, and `&&`/`||` operand, as rustc instruments them. Workload: `honk0 test` (JIT) with an empty cache, release
build. `build.rs` is excluded.

| Measure | Covered |
|---|---|
| branches | 83.3% (23,584 / 28,299) |
| lines | 93.5% (68,720 / 73,535) |
| regions | 93.3% (87,373 / 93,631) |

| Module | Branches | Lines |
|---|---|---|
| `typecheck` | 83.5% of 13,463 | 94.2% of 31,705 |
| `codegen` | 87.3% of 5,376 | 95.6% of 14,804 |
| `bce` | 89.0% of 2,290 | 95.7% of 5,050 |
| `parser` | 83.6% of 1,518 | 95.6% of 4,333 |
| `optimize` | 83.4% of 1,278 | 95.5% of 3,230 |
| `lower_effects` | 88.4% of 1,082 | 97.4% of 3,385 |
| `lexer` | 78.0% of 386 | 92.6% of 958 |
| `dump` | 79.9% of 398 | 89.3% of 1,008 |
| `ast`, `instances`, `clone` | 81.1% of 900 | 95.9% of 3,589 |
| driver, toolchain, packages¹ | 54.7% of 1,122 | 69.0% of 3,822 |
| resolve, erasure, other | 74.1% of 486 | 89.1% of 1,651 |

¹ `cli`, `main`, `runner`, `exec`, `jit`, `tool_cases`, `toolchain*`,
`tcc_exe`, `packages`, `loader`, `baseline`, `frontmatter`, `spec_links`,
`diag`.

## Largest uncovered regions

Guesses, not findings. "Not contract" means no acceptance case can reach
it; "missing case" means the specification allows a case that would.

honkc (branch outcomes missed / measured):

| Region | Missed | Guess |
|---|---|---|
| `syntax/parse*.honk` (8 files) | 1,505 / 1,836 | second parser, used by `generate-fuzzers` (4 tool cases) and the `parse`/`dump` aids; missing cases |
| `syntax/dump_*.honk` | 633 / 633 | `honkc dump`, not contract |
| `front/d0_*.honk` | 510 / 692 | `--dump-after` AST dump, not contract; only type rendering is reached |
| `tc/tc_builtins_holders_check.honk` | 194 / 539 | globals holding references into a shrunk array; missing rejection cases |
| `proof/proof_ob.honk` | 145 / 176 | `obligations` reporting, 6 tool cases; missing cases |
| `driver/selftest.honk` | 136 / 136 | `selftest`, not contract |
| `driver/stage_tool.honk` | 127 / 244 | C toolchain discovery; error paths and overrides |
| `proof/proof_norm.honk` | 123 / 490 | normalization and unfolding; missing proof cases |
| `driver/fuzzgen_emit.honk` | 113 / 144 | `generate-fuzzers` emission; missing cases |
| `tc/tc_kill_params.honk` | 106 / 380 | shrinks under storage behind a parameter; missing rejection cases |
| `tc/tc_exprs_lval_operands.honk` | 105 / 535 | held-operand paths; missing cases |
| `proof/proof_exec.honk` | 99 / 378 | obligation generation for rarer expressions; missing cases |
| `tc/tc_roots_exemplars.honk` | 97 / 291 | `check_exemplars` is dead: `exemplars` is never set |
| `tc/tc_exprs_init_lit.honk` | 94 / 378 | `init_order_safe` operand kinds; spec silent (open question F12) |
| `core/core_ast_token.honk`, `front/p0_util.honk` | 125 / 200 | total token maps whose callers pass only operators; dead arms |

honk0 (branches missed / total):

| File | Missed | Guess |
|---|---|---|
| `typecheck/builtins_holders_check.rs` | 115 / 288 | `GlobalReach` runs twice; missing rejection cases (as honkc) |
| `packages.rs` | 80 / 108 | package sources and cache keys; missing tool cases |
| `runner.rs` | 77 / 172 | `test --parse` and other modes `test` does not take |
| `typecheck/calls_extern.rs` | 75 / 254 | `same_record` mismatch outcomes; missing cases |
| `typecheck/exprs_casts.rs` | 74 / 276 | `let … else` invariants (dead) and cast pairs; missing cases |
| `typecheck/flow_prov.rs` | 70 / 302 | provenance of held references; missing cases |
| `codegen/emit_spec.rs` | 68 / 446 | `alias_target` and global byte views; missing cases |
| `typecheck/exprs_init_lit.rs` | 68 / 236 | `init_order_safe` as honkc; spec silent (F12) |
| `lexer/literals.rs` | 65 / 240 | `0b` literals (§2.2) never lexed: missing case; `_` separators: dead or missing rejection |
| `typecheck/builtins_callee_live_shrinks.rs` | 63 / 240 | live shrinks across callees; missing cases |
| `typecheck/builtins_kill.rs` | 62 / 358 | multi-line diagnostic wording; error paths |
| `codegen/coverage.rs` | 61 / 66 | instrumented builds only, not contract |
| `typecheck/builtins_holders.rs` | 59 / 240 | holder pointing into a seen array; missing cases |
| `typecheck/exprs_init_stmt.rs` | 58 / 264 | used-after windows; missing cases and invariants |
| `parser/top.rs` | 57 / 228 | import and declaration-head error paths; missing parse rejections |

`toolchain.rs` (52 / 104) is the native path; `honk0 test --native`
reaches it.

## Reproducing

honkc, from the repository root (`OUT` must not exist):

```
ROOT=$PWD
cargo build --release -p honk0 --example build_coverage
cp target/release/examples/build_coverage /tmp/build_coverage
cd crates/honk0/examples && python3 run_source_coverage.py \
  --source-root "$ROOT" --output "$OUT" \
  --builder /tmp/build_coverage --backend native
```

`$OUT/report.json` has `by_kind` and `by_file`, `$OUT/sites.tsv` every
site; component figures add `by_file` over `honkc/<dir>/`, with branch
outcomes the kinds other than `statement` and `function`. The run takes
about 4 minutes and 1 GB.

honk0 (`cargo-llvm-cov` and a nightly toolchain with `llvm-tools`):

```
export CARGO_TARGET_DIR=target/llvmcov XDG_CACHE_HOME=$(mktemp -d)
cargo +nightly llvm-cov run --branch --no-report --release -p honk0 \
  --bin honk0 -- test
cargo +nightly llvm-cov report --branch --release -p honk0 \
  --ignore-filename-regex 'build\.rs$'
```

A warm cache skips toolchain probes and lowers the figures slightly.
