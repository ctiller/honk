# Kernel handover: proposal

Part of [DESIGN.md](DESIGN.md); questions are in [QUESTIONS.md](QUESTIONS.md).
Proposal for Q5, meeting Q4 and Q10. A VM's **blackout** is the time its
vCPUs are stopped; the target is under 1 ms, independent of how many VMs
there are and how much memory they hold. A VM is **degraded** while some of
its exits wait. Updating the kernel is a privileged operation: a
`KernelUpdate` capability, granted to the VM that develops the kernel (DESIGN.md §4),
which passes the new image.

## State moves as a program

* Each image defines a **hook set**: versioned operations that build its
  state (start a VM, add a vCPU with its registers, adopt a nested page
  table at a physical address, record a grant, adopt a device, arm a
  timer, ...), and an interpreter for WebAssembly modules whose imports
  are those hooks.
* Each image has an **emitter**: given one VM, or the global state, and a
  receiver's hook set, it writes a module whose run makes those calls.
* The contract between images is the hook set, not a byte format: a new
  image accepts its predecessors' hooks. A rollback is the same move in
  reverse, the newer image emitting for the older image's hooks.
* Each hook checks its arguments against the receiver's invariants (no
  frame held twice, tables agreeing with grants), and the interpreter
  bounds a module's instructions and memory, so a wrong module fails the
  move it carries and starts a rollback.
* Large state moves by physical address, not by copy: nested page, IOMMU
  and interrupt-remap tables, control blocks and guest memory stay in place
  and in use, so a module grows with a VM's records, not its memory.

## Sequence

1. **Prepare** (every VM on the old image): load, check and map the new
   image into the kernel region every mm shares, so it is mapped once, not
   per VM. It starts with empty state.
2. **Global move**: the old image stops changing the global shard (no VM
   starts, grants between VMs or scheduling changes; exits needing these
   wait, so every VM is degraded), emits the global module, and the new
   image runs it.
3. **Per-VM moves**, several at once: stop VM X's vCPUs (its blackout
   begins), emit X's module, run it in the new image, and resume X from
   the new image, which from then on takes X's exits (under VMX each
   VMCS's host entry points at it; under SVM an exit returns to the image
   that ran `VMRUN`). Other VMs keep running on
   whichever image holds them. X's blackout grows with X's records only. If
   that passes 1 ms, X's module is emitted while X runs and followed by
   the changes made since, so the blackout covers only those.
4. **End**: when the last VM has moved, global changes resume on the new
   image. Until the handover commits (Q13), the old image stays mapped, so
   VMs can move back.

Guest time keeps running (Q4): the TSC is not stopped, and a timer due
during a blackout fires on resume, late by at most the blackout. While both
images run, each CPU runs whichever image holds the VM it was running;
which takes interrupts that belong to no VM (the kernel's timer, IPIs) is
settled when milestone 4 is built. Milestone 4 measures each VM's blackout
and how long it is degraded.

