# Compiler architecture status

`honkc check honkc/main.honk` runs parsing, proof erasure, effect lowering,
type checking, proof checking, optimization, and bounds-check elimination.
`honkc build --trust=unverified -O0 honkc/main.honk -o stage.c` additionally
emits C99.
Both commands completed in the Linux bootstrap run.

* **Storage**: there is no shared tagged map; each pass keeps its tables
  in its own capability state, as rows by id or dictionaries.
* **Proofs**: checking and obligation reporting run without `--admit`.
  `honkc obligations -o x.lean` states each proven obligation's VCs over
  its source expression; `honkc/proof/lean/gate.sh` checks them with
  `lean` and cross-checks them against `honki` (`honkc/proof/lean/README.md`).
  Last run, over the 266 `ok` cases of `tests/proofs/`: 348 proven
  obligations, whose 362 theorems Lean accepts, 260 of them tied to the
  source; 1317 recorded valuations agree with honki; no failures, 177
  listed gaps. The theorems are proved by Lean's `omega`, not by honkc's
  own proofs.
* **Kernel**: `crates/lean-kernel/src/lib.rs` defines only universe levels.
  There is no implemented kernel checker or certified proof-artifact
  fixed point.
* **Bounds checks**: `honkc test` does not validate `// bce:` annotations.
