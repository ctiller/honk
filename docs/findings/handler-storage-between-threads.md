# Can handler storage move between threads?

A handler installation stays with the thread that installed it
(`docs/design/03.7-capability-instances.md`), and workers share only
atomics and typed queues of flat values
(`docs/design/language/11.2-concurrency.md`). A kernel keeps each VM's
state in handler storage, but that VM's exits arrive on whichever
processor ran its vCPU, so the state is needed on several threads in turn.
Today the only route is to keep it on one worker and message that worker.

Is there to be a way to hand a handler's storage from one thread to
another, exclusively and with a run-time or proved guarantee that the
sender no longer uses it (a `tracked` handle, as `Program<p>` is for a
built program, language §11.3), or is message passing the model?
