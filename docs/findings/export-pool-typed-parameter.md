# May an `export fn` take a type naming a capability pool?

`docs/design/03.7-capability-instances.md` (Threads) says "workers,
queues, and foreign calls cannot take types naming a capability pool".
`docs/design/language/07.10-extern-fn.md` lists the types that cross the C
boundary, and its bar on "internal references" reads as covering a
pool-relative reference, but not plainly a pool-typed index such as `u32
in Graph.nodes`. `docs/design/language/07.11-c-exports.md` bars default
and resizable-array parameters on an export and says nothing of pool
types.

An export is an entry point (`docs/design/03.6-entry-points.md`), where
only defaults are installed, so which installation of the pool an index it
receives names is unclear. honk0 (2026-12-12) has no settled answer:
`check` accepts `export fn f(i: u32 in Graph.nodes) -> u32 / { Foreign }`,
and `build` stops with an internal error at
`crates/honk0/src/codegen/emit_globals_main.rs:498`.

Question: is an `export fn` a "foreign call" in the 03.7 sense, so its
parameters and result may not name a capability pool (index or relative
reference), or may an export take such an index, and if so which pool
does it name?
