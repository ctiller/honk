# Where do VM exits get handled, and what is a delegatee?

`os/DESIGN.md` §1 makes VMs the delegatees and keeps the kernel off a
guest's path to what it holds. Exits still happen (I/O to emulated
devices, control-register writes, interrupts not posted), and someone
decides each one.

* **In the kernel** (as KVM): each exit is a call into Honk kernel code;
  fastest, but all device emulation is kernel code.
* **A per-VM monitor at lower privilege** (as NOVA, seL4): the kernel
  forwards exits it does not handle; emulation bugs stay in one VM's
  monitor; costs a privilege switch per exit.
* **Per-VM monitor as Honk code in the kernel, isolated by the language**:
  the monitor gets only the capabilities for its VM (rows, effects §3.1,
  `docs/design/03.7-capability-instances.md`) and runs in its VM's mm
  (`os/DESIGN.md` §1); no privilege switch, but within its shard its
  isolation rests on honkc.
* **Passthrough only**: guests get real or paravirtual devices and the
  kernel handles only the architectural exits.

Related: may something other than a VM (a library OS or a driver in Honk)
be a delegatee, and may a guest see which physical resources it holds?
