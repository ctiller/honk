# `run_exit_low_bits` in honkc's lag

`tests/baseline/honkc.txt` lists `tests/tools/run_exit_low_bits.honk` under
lag, "honki passes these", but `honki` runs no tool cases (testing.md) and
`honk0` passes it only under `--admit`; it is incomplete. `honkc run` itself
exits 253; `honkc test`'s tool runner reports the failure.
