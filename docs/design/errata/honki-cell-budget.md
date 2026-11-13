# honki's live-cell cap ignores fuel

`honki/run/state.honk`'s `CELL_BUDGET = 16777216` empties the fuel once
live cells pass it, so `xs.resize(17000000, 1)` ends "out of fuel" even
under `--fuel 100000000000`, where main's honki printed 17000000; targets
§5.2's `total` ("some fuel suffices") fails. Fix: tie the cap to fuel or
make it a run parameter.
