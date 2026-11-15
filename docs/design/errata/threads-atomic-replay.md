# honki runs a continued thread's atomics twice

Threads share globals (targets §5.1) and each atomic operation happens once
(language §11.1), but `honki` re-runs a continued thread from its start
without logging atomics: one `hits.add(1)` before a pause leaves
`hits.load()` at 2 after `thread_wait`. Fix: log atomic results for replay.
