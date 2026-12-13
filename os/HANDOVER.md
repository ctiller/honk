# Kernel handover: proposal

Part of [DESIGN.md](DESIGN.md); questions are in [QUESTIONS.md](QUESTIONS.md).

Proposal for Q5, meeting Q4 and Q10. A **blackout** of a VM is an interval
in which the handover keeps all its vCPUs from running guest code, stopped
or waiting; the target is that each lasts under 1 ms, independent of how
many VMs there are and how much memory they hold. A VM is **degraded**
while the handover stalls some of its vCPUs (an exit waiting, or a slice
of the handover's work displacing it) while the others run; how long is
said under Sequence. Updating the kernel is a privileged operation: a
`KernelUpdate` capability, granted to the VM that develops the kernel
(DESIGN.md §4), which passes the new image.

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
  move it carries. What follows a failed move is Q13.
* Large state moves by physical address, not by copy: nested page, IOMMU
  and interrupt-remap tables, control blocks and guest memory stay in place
  and in use. A module grows with a VM's records; checking adopted tables
  against grants walks them, which grows with the VM's mapped memory, so
  that walk runs before the blackout (step 3).

## Sequence

1. **Prepare** (every VM on the old image): load, check (Q13) and map the new
   image into the kernel region every mm shares, so it is mapped once, not
   per VM. It starts with empty state.
2. **Global move**: the old image stops changing the global shard (no VM
   starts, no grants between VMs, no vCPU moving to another CPU; each CPU
   goes on running the vCPUs assigned to it, and exits needing a global
   change wait), emits the global module, and the new image runs it.
3. **Per-VM moves**, several at once, each in two parts:
   1. While VM X runs on the old image, the old image emits X's module and
      the new image runs it, walking X's tables; the old image goes on
      handling X's exits and marks what they change.
   2. Stop X's vCPUs (its blackout begins), emit and run a module for the
      marked changes, and resume X from the new image, which from then on
      takes X's exits (under VMX each VMCS's host entry points at it;
      under SVM an exit returns to the image that ran `VMRUN`).

   Part 2 grows with the changes X's exits made during part 1, not with
   memory or the number of VMs; if they would take it past 1 ms, part 1
   repeats over them. If repeating does not shrink them, each of X's exits
   that would change its shard is held for a while under 1 ms before it is
   handled (X is degraded), slowing X's changes until part 1 catches up;
   if even holds near 1 ms cannot, X's move, and so the window, does not
   end until X makes fewer changes. Either way part 2 stays under 1 ms. Other VMs keep running on whichever
   image holds them.
4. **End**: when the last VM has moved, global changes resume on the new
   image. Until the handover commits (Q13), the old image stays mapped, so
   VMs can move back.

The **window** runs from step 2 to step 4: the global module's run plus
every VM's move, divided by how many moves run at once. It grows with the
number of VMs, their records and their mapped memory, and stays open while
a VM whose changes do not shrink keeps its move from ending. Within it,
exits needing a global change wait until it ends, and a VM whose changes
did not shrink has its own-shard exits held as above.

A VM's blackouts are then part 2, the holds above and the slices below.
Each stalls a vCPU for under 1 ms, and a vCPU so stalled runs guest code
before the handover stalls it again, so its stalls never join; an interval
with every vCPU stalled ends when the first resumes, so it too is under
1 ms. The exception: a VM all of whose vCPUs wait for a global change (a
one-vCPU VM making one such exit) is in a blackout until the window ends,
which grows with the window. Keeping that short, or letting global changes
go on through the window, is for milestone 4's measurements to settle.

Guest time keeps running (Q4): the TSC is not stopped, and a vCPU's timer
due while it is stopped or waiting fires when it runs again, late by that
stall. The handover's own work (loading the image, the global module, each
part 1) runs in slices shorter than 1 ms; on a CPU with no spare time,
each slice stalls the vCPU it displaces, and is a blackout of its VM when
that VM has no other vCPU running. While both images run, each CPU runs
whichever image holds the VM it was running; which takes interrupts that
belong to no VM (the kernel's timer, IPIs) is settled when milestone 4 is
built. Milestone 4 measures each VM's blackout and the degraded span.
