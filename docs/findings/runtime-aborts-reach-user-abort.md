# Do runtime and standard-library aborts reach a user `with Abort`?

`docs/design/language/09.3-runtime-checks.md` ("Unhandled aborts") says an
abort the standard library or runtime makes with its own message
(`slot_pool.free` of a foreign slot, `qlimit` of zero, `thread_wait` on an
unknown worker) "is reported the same way" as an unhandled `Abort::abort`,
with only its status and prefix contract. It does not say whether such an
abort is an `Abort::abort` operation that an enclosing `with Abort` (or
`with Check`) handles, or a report that bypasses handlers.

Today the C runtime raises them through `gs_abort` (for example
`crates/honk0/src/runtime/threads.rs` around lines 285 and 433), which
longjmps to the nearest catch frame, so a user `with Abort` takes them.
honki does not run threads.

Question: are these aborts operations a `with Abort` handles (so each
runtime call that can make one needs an exit edge to the handler,
honkc/le/EFFECTS.md §3.7), or reports that end the process (or a contained
worker) whatever handlers are installed?
