# A worker's start overwrites the main thread's stack limit

Worker threads: `docs/design/language/11.2-concurrency.md`.

`gs_thread_main` (`crates/honk0/src/runtime/threads.rs`) calls
`gs_native_stack_init()` before setting `gs_current_thread_id`, so
`GS_SET_STACK_LIMIT` also stores the worker's limit into the global
`gs_main_stack_limit`. Only the inline stack checks of modules that start no
thread read that global (C `gs_stack_check` macro without GS_NEED_THREADS,
honkc x64 `StackCheck` without `gs_ir_thread_spawn`), so nothing observes it
today; any change that reads it in threaded programs will.
