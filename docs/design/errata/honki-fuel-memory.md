# honki's fuel doesn't bound its memory

`spend` in `honki/run/state.honk` says fuel bounds honki's memory, but
`alloc` and `aseg` push cells after fuel runs out: under `--fuel 1000`,
`xs.resize(60000000, 1)` uses 2.6 GB before ending out of fuel, and
`resize(200000000, 1)` passes 6 GB; past 8 x 2^25 cells a run ends out of
fuel whatever its fuel, so targets §5.2's `total` fails above that size.
Fix: end the run before pushing once fuel is spent, and drop the fixed
pool limit.
