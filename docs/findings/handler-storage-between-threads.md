# Can handler storage move between threads?

A handler installation stays with the thread that installed it
(`docs/design/03.7-capability-instances.md`), and workers share only
atomics and typed queues of flat values
(`docs/design/language/11.2-concurrency.md`). A kernel keeps each VM's
state in its own storage, and that VM's exits arrive on whichever
processor ran its vCPU, so the state is needed on several threads in turn.
Flat state can travel: a foreign caller may pass the same `T&` to exports
on several threads whose calls do not overlap
(`docs/design/language/07.11-c-exports.md`), and the export may install a
handler over it. State in a pool cannot: a pool is a resizable array,
which an export may not take (§7.11), and a handler installation stays
with the thread that installed it (effects §3.7). For it the route today
is to keep it on one worker and message that worker.

Is there to be a way to hand a handler's storage from one thread to
another, exclusively and with a run-time or proved guarantee that the
sender no longer uses it (a `tracked` handle, as `Program<p>` is for a
built program, language §11.3), or is message passing the model?
