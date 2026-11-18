# Bootstrap status

The latest full acceptance checks use the `4a9ee1f1` corpus on Linux
x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0: 125 failures in `honk0`
and 129 in `honkc`. The array/enum repair removed nine failures in each
compiler; the subsequent recursion-recheck memory change preserves the
remaining failure set. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `f16f7e81` against that corpus,
  including native strict C99 acceptance and the standalone C gate.
  The workspace run took 399.13 seconds on one CPU. Twenty-six focused
  array/enum ASan/UBSan runs and two recursion-recheck probes pass;
  the cached `honkc` runtime object used by the former is not
  sanitizer-instrumented.
* **Bootstrap acceptance**: `honk0 test` verifies 4,644 files, matches
  2,555 rejection tests, executes 1,611 programs and runs 29 tool cases:
  125 known failures and no unlisted failures. The memory candidate's
  run took 44.38 seconds on one CPU. Proof-only rejections are skipped
  after earlier phases under admission; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 69 known failures and
  60 unlisted failures, 129 in total, in 117.87 seconds on one CPU.
  It runs programs through the native C toolchain. The acceptance gate
  is not green. With `PWD` absent, passing an absolute `--stdlib` path
  adds a prelude failure: it is loaded twice.
* **Added cases**: the 13 cases added through `891326a2` were checked
  separately with both compilers and the memory candidate. Nine pass;
  four fail and are listed in both compiler baselines. The memory
  change introduces no difference on these cases. These observations
  do not replace a full acceptance run at that head.
* **Reference interpreter**: `honki/driver/main.honk` at `9ef5a137`
  compiles via the repaired `honkc` and a separate strict C99 native
  compilation. No new interpreter acceptance run is recorded here.
  At `8322dc30`, `honki test --failing` reports 3,164 passed, 705 known
  failures (145 not defined yet), 181 unlisted failures and no stale
  baseline entries. The acceptance gate is not green.
* **Bootstrap chain**: `honk0` at `35911eec` emits the compiler C in
  83.65 seconds with a measured peak of 4.39 GiB; a separate strict C99
  native compilation passes. That compiler emits C byte-identical to
  the successive self-built compilers at `1843ade0`: 35,310,705 bytes,
  SHA-256 `207e28797e35d1805d1a73a35cad6285d4902e229342a534798e3c3cedb4d8e9`.
  A 4 GiB bootstrap attempt ran out of memory.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
