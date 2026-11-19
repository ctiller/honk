# `fuzz`

Differential fuzzers for `stdlib/` modules, built and run as in
[`ports`](../ports/README.md); [`oracles.py ordmap`](../ports/oracles.py)
builds the shared oracle, [FreeBSD's red-black tree](oracle/ordmap.c).

| Module | Fuzzer | Oracle |
|---|---|---|
| [`hash_set`](../stdlib/hash_set.honk), `dictionary` `keep_if` | [fuzz_diff](hash_set/fuzz_diff.honk) | FreeBSD 14.3.0 `sys/tree.h` |
| [`btree`](../stdlib/btree.honk) | [fuzz_diff](btree/fuzz_diff.honk), [bench](btree/bench.honk) | FreeBSD 14.3.0 `sys/tree.h` |
| [`persistent_map`](../stdlib/persistent_map.honk) | [fuzz_diff](persistent_map/fuzz_diff.honk), [bench](persistent_map/bench.honk) | FreeBSD 14.3.0 `sys/tree.h` |
