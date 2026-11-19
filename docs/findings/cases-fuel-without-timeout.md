# Ok cases outrun "short" interpretation fuel and carry no `timeout`

`honki test` gives each run the fuel of its case's `timeout`
(`docs/rules/testing.md`; `honki/driver/suite.honk`'s `fuel_of`, "short"
by default). These cases have no `timeout`, run out of "short"'s fuel in
`honki`, and match their oracles when marked:

* `timeout: "moderate"`: `tests/coverage/opt_tre_become.honk`,
  `opt_tre_become_in_loop.honk`, `opt_tre_become_relative_and_value_loops.honk`,
  `opt_tre_become_stack.honk`, `tests/runtime/trim_memory_construction.honk`,
  `tests/stdlib/stdlib_regex.honk`;
* `timeout: "long"` (not "moderate"): `tests/coverage/opt_tre_become_shapes.honk`,
  `tests/stdlib/stdlib_each_utf8.honk`, `tests/stdlib/stdlib_base64.honk`,
  `tests/codegen/loop_invariant_divisors_32.honk`, and
  `tests/runtime/trim_memory.honk` (with its limited-array lines removed,
  which honki rejects, `docs/findings/honki-limited-retained-reference.md`;
  it finishes, so no loop, in about 20 s and 1.5 GB).

* `timeout: "eternal"` (not "long"): `tests/stdlib/stdlib_slice_pool_model.honk`
  (matches with 2,000,000,000 fuel).

`tests/stdlib/parse_flt_reference.honk` still runs out under "long".

Options: mark each with the `timeout` it needs; or shrink their
workloads; or give "short" more fuel (all cases' failing runs then take
longer).
