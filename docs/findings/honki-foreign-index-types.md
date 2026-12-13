# honki accepts index types at `extern fn` and `export fn` boundaries

`docs/design/language/03.11-index-and-bound-types.md` (Exclusions):
"Threads, queues, and foreign function interfaces (`extern fn`,
`export fn`) cannot pass index types (§11.2, effects §3.7)."

honki's thread check rejects a type holding an index (`holds_index`,
`honki/check/threads.honk`), but its C-boundary check (`no_cross` and
`foreign_sig`, `honki/check/foreign.honk`) has no such test, so
`honki check` accepts `export fn f(i: u32 in Graph.nodes) -> u32
/ { Foreign }` and the same parameter on an `extern fn`. No acceptance
case under `tests/errors_tc/` covers an index type at either boundary.

Expected: both are rejected, as the thread case is. honk0 shows the same
lag (2026-12-12: `check` accepts the export; `build` stops with an
internal error at `crates/honk0/src/codegen/emit_globals_main.rs:498`).
