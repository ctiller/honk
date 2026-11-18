# Six ok cases outrun "short" interpretation fuel and carry no `timeout`

`honki test` gives each run the fuel of its case's `timeout`
(`docs/rules/testing.md`; `honki/driver/suite.honk`'s `fuel_of`, "short"
by default). Six cases with no `timeout` run out of "short"'s fuel in
`honki` and match their oracles under `timeout: "moderate"`:

* `tests/coverage/opt_tre_become.honk`, `opt_tre_become_in_loop.honk`,
  `opt_tre_become_relative_and_value_loops.honk`, `opt_tre_become_stack.honk`
  (out of fuel at 40M steps, done by 100M);
* `tests/runtime/trim_memory_construction.honk` (likewise);
* `tests/stdlib/stdlib_regex.honk` (done by 40M).

Options: mark each `timeout: "moderate"`; or shrink their workloads;
or give "short" more fuel (all cases' failing runs then take longer).
