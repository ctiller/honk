# honki accepts index types in foreign and worker signatures

`docs/design/language/03.11-index-and-bound-types.md` (Exclusions):
"Threads, queues, and foreign function interfaces (`extern fn`,
`export fn`) cannot pass index types (§11.2, effects §3.7)."

honki rejects a queue element holding an index (`holds_index`,
`honki/check/threads.honk`), but its C-boundary check (`no_cross` and
`foreign_sig`, `honki/check/foreign.honk`) has no such test, so `honki
check` accepts `export fn f(i: u32 in Graph.nodes) -> u32 / { Foreign }`
and the same parameter on an `extern fn`. A worker's parameters are
likewise checked only for flatness (`honki/check/threads.honk`), though
`docs/design/language/11.2-concurrency.md` says they name no capability
pool. No acceptance case under `tests/` has an index type in a foreign or
worker signature.

Expected: each is rejected, as a queue element holding an index is.
