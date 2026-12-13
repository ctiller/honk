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
handler over it. A pool itself cannot be an export parameter (§7.11);
whether a reference to a struct ending in one can is
`docs/findings/foreign-reference-to-frame-object.md`. A handler
installation stays with the thread that installed it (effects §3.7), so
unless that finding admits it, pool state stays on one worker that the
others message.

Is there to be a way to hand a handler's storage from one thread to
another, exclusively and with a run-time or proved guarantee that the
sender no longer uses it (a `tracked` handle, as `Program<p>` is for a
built program, language §11.3), or is message passing the model?
