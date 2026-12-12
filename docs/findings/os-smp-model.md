# How does the kernel run on several CPUs?

Honk workers share only atomics and talk through typed queues
(`docs/design/language/11.2-concurrency.md`), and a handler installation
stays with the thread that installed it (effects §3.7). `os/DESIGN.md` §1
puts each VM's state in its own shard; a VM with vCPUs on several CPUs
needs its shard on each of them, and the global shard is used by all.

* **Shard per thread**: each VM shard belongs to one kernel worker, and
  a vCPU exit on another CPU becomes a message to it (as Barrelfish).
  Fits §11.2; adds a message round trip to cross-CPU exits.
* **Shard handed between CPUs**: whichever CPU handles a VM's exit holds
  its shard for that exit, serialized by an atomic; needs a way to hand
  handler storage between threads that §11.2 lacks.
* **One CPU per VM's kernel work** (vCPUs of one VM share a physical CPU
  for exit handling), with the global shard changed only by messages.
* **Single CPU** until milestone 6 and decide then.

Also: how does a change to another VM's shard (a grant or revocation
started while handling one VM, `os/DESIGN.md` §2) reach it: a request the
other VM's kernel code applies in its own mm, or a temporary mapping of
that shard? Does `thread_spawn` on the kernel target start an application
processor, and are vCPUs pinned to physical CPUs or scheduled?
