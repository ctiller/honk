# How does the kernel run on several CPUs?

Honk workers share only atomics and talk through typed queues
(`docs/design/language/11.2-concurrency.md`), and a handler installation
stays with the thread that installed it (effects §3.7). The kernel's state
(`os/DESIGN.md` §1) lives in handler storage, so it cannot be shared
between CPUs as ordinary memory.

* **A kernel per CPU** (multikernel, as Barrelfish): each CPU is a worker
  owning a partition of the state, and CPUs exchange messages for grants
  and revocations that cross partitions. Matches §11.2 directly.
* **One state, one CPU at a time**: a lock (an atomic) serializes kernel
  entry across CPUs, with the state passed to whichever holds it; needs a
  way to hand handler storage between threads that §11.2 does not have.
* **Single CPU** until milestone 6 (`os/DESIGN.md` §4) and decide then.

Also: does `thread_spawn` on the kernel target start an application
processor, and are vCPUs pinned to physical CPUs or scheduled?
