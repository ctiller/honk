# Memory access over the tape has no choices or default

`docs/design/05.5-runs-threads-and-the-tape.md` lists memory access
(§5.1) among the interfaces a run may drive "over the tape rather than
fixed run inputs", and says a spent tape "gives each the default this
section names", but it names no default for memory and no choice a memory
access draws. `docs/design/05-reference-semantics.md` §5.1 asks only that
memory access go through a capability a caller can substitute. Also
silent: whether the global initializers' compile-time evaluation (language
§11.1), which the checker runs, is under a caller's memory handler.

Evidence: `honki/run/memory.honk` declares `Memory` and honki's handler
`Store`; `honki::run` (`honki/honki.honk`) installs a fresh `Store` around
every run, `load`'s initializer runs included, so no run draws a memory
choice from the tape, and only `start`, `run_main` and `call` can run under
another handler.

Fix, one of: drop memory access from §5.5's list (memory is substituted by
a handler, not driven by the tape); or define what a memory access draws
from the tape and its spent-tape default. Either way, say whether the
checker's initializer evaluation runs under the caller's memory handler or
honki's own.
