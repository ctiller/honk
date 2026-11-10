# Compiler architecture status

`honkc check honkc/main.honk` runs parsing, proof erasure, effect lowering,
type checking, proof checking, optimization, and bounds-check elimination.
`honkc build honkc/main.honk -o stage.c` additionally emits C99.
Both commands completed in the Linux bootstrap run.

* **Storage**: `honkc/core/` still contains a shared tagged map used by
  several passes alongside dedicated arrays. Shared-map removal is incomplete.
* **Proofs**: checking and obligation reporting run without `--admit`.
  The acceptance baseline records unsound branch, loop, scope, mutation,
  theorem, and verified-contract handling. The compiler's `proven` label
  does not establish Lean-kernel verification.
* **Kernel**: `crates/lean-kernel/src/lib.rs` defines only universe levels.
  There is no implemented kernel checker or certified proof-artifact
  fixed point. Lean/SMT obligation export is not that pipeline.
* **Bounds checks**: `honkc test` does not validate `// bce:` annotations.
  The execution-suite results are recorded in the bootstrap status.

The latest suite commands and results are in [bootstrap.md](bootstrap.md).
