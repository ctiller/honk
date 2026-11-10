# Compiler architecture status

`honkc check honkc/main.honk` runs parsing, proof erasure, effect lowering,
type checking, proof checking, optimization, and bounds-check elimination.
`honkc build honkc/main.honk -o stage.c` additionally emits C99.
Both commands completed in the Linux bootstrap run.

* **Storage**: `honkc/core/` still contains a shared tagged map used by
  several passes alongside dedicated arrays. Shared-map removal is incomplete.
* **Proofs**: checking and obligation reporting run without `--admit`.
  Remaining acceptance failures include recursive proofs, signed
  division/modulo reasoning, and runtime contracts. The compiler's `proven`
  label does not establish Lean-kernel verification.
* **Kernel**: `crates/lean-kernel/src/lib.rs` defines only universe levels.
  There is no implemented kernel checker or certified proof-artifact
  fixed point. Lean/SMT obligation export is not that pipeline.
* **Bounds checks**: `honkc test` does not validate `// bce:` annotations.
  The execution-suite results are recorded in the bootstrap status.

Revision-qualified suite results are in [bootstrap.md](bootstrap.md).
