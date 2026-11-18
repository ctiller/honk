# honki misses a pool value a callee passes to an outer handler

`docs/design/03.7-capability-instances.md`: a value naming a pool cannot
outlive the `with` that handles it. `exits_judge` in
`honki/check/poolregion.honk` judges what the region itself passes to a
member whose handler is installed outside it
(`tests/effects/pool_effect_escape_reject.honk`), but not what a function
the region calls passes so: with `fn send() / { Pool, Esc<u32 in
Pool.nodes> } { Esc::out(2 as (u32 in Pool.nodes)); }`, `with Arena(b) {
send(); }` under `with Esc<...> { effect out(v) { unwind v } }` is
accepted, and the unwound index then indexes the outer pool.

Fix: judge, for each function the region reaches, its member calls whose
capability no `with` between them and the region handles.
