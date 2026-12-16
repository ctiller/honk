# Stand-in: VM exits return from an extern; interrupts stay in C

Open: `docs/findings/hardware-entry-points.md`. The hypervisor slice
avoided new entry points, for Craig's audit.

* A VM exit is not an entry. Honk calls extern fn hw_vmrun(vmcb,
  vmcb_pa, ram, ctl, regs) (then in os/hv/hw.honk); its assembly saves the host registers,
  runs VMRUN, and returns at the exit with the guest's registers in
  `regs`. The exit loop is ordinary Honk with its own handlers in scope.
  Why: §7.10 (`docs/design/language/07.10-extern-fn.md`) covers it
  already, and an exit then needs no frame convention, capabilities or
  defaults of its own (its Q1 and Q2).
* Maskable host interrupts never reach Honk. They stay masked while Honk
  runs (an NMI does not, but its handler only returns); one arriving in
  the guest causes an exit, and Honk then takes it
  through `hw_ack_intr` (STI; NOP; CLI) into a C handler
  (`os/hv/shim/hw.c`) that only acknowledges it. So nothing that runs
  on an interrupt touches Honk state (its Q3). Faults on the host stop the
  machine.
* The cost is that the CPU waits in VMRUN or HLT, so the design's per-CPU
  scheduler and device interrupts for drivers would need Q1 answered.

Is "the hardware returns into a blocked extern call" an acceptable
general shape for exits, with interrupts as their own entry kind later?

Craig, 2026-12-14: no; exits need an entry kind too, designed with the
one for interrupts and exceptions.

Superseded: exits and interrupts enter as trap fns
(`docs/findings/trap-fn.md`); hw_vmrun was removed.
