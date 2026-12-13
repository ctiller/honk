# Design questions

Choices [DESIGN.md](DESIGN.md) leaves to Craig. Answered ones keep his
words of 2026-12-13 and say where the design applies them; open ones keep
their options. Gaps in Honk itself are findings in `docs/findings/`
instead (GAPS.md).

## Answered

* **Q1. Virtualization target**: "both" (x86-64 SVM and VMX, behind one
  `Vcpu` capability). DESIGN.md §1.
* **Q2. Boot protocol**: "uefi". DESIGN.md §1; GAPS.md gaps 3 and 11.
* **Q3. Exits, emulation and exposure**: "tiered: kernel (per vm,
  escalating to global if needed) or lower priv monitor, depending on exit
  and isolation level, some vms can see physical hardware -- i expect a gpu
  os that handles that hardware directly, the same for storage maybe
  multiple, and most application operating systems will be completely
  isolated". DESIGN.md §1 (Exits), §2. The rest of Q3 is Q12 and Q14.
* **Q4. Handover**: "target, guest time keeps running ticks are handled,
  priviledged operation to update the kernel -- once bootstrapped [the agent]
  will run in a guest os and develop the kernel it's running on, we should
  have a rollback". HANDOVER.md; DESIGN.md §4. What checks the image,
  and when a handover commits or rolls back, is Q13.
* **Q5. State evolution**: "propose that each kernel writes a wasm program
  that can program its state against a set of hooks, and the new kernels
  run that program in an interpreter". The proposal is [HANDOVER.md](HANDOVER.md), for
  Craig's review.
* **Q7. A failed check in the kernel**: "kernel should never fail - ok to
  eject a misbehaving vm though; consider recovery for central services".
  DESIGN.md §1 (The kernel never fails), §2.
* **Q10. Limits**: "we can start new vms -- the 1ms O(1) is about blackout
  time -- how long do the vms become degraded". Read as: VMs start while
  the system runs, so global state may grow; the 1 ms O(1) bound is on
  each interval a VM is stopped (a blackout), and the design must say how
  long VMs run degraded. DESIGN.md §1 (Shards), §3.
* **Q11. Shard representation**: "see previous answers". Derived from Q5:
  the next image rebuilds state by running a program, never reading the
  last image's records, so each image picks its own representation.
  DESIGN.md §1 (Shards).

## Open

### Q6. Several CPUs

How a VM with vCPUs on several CPUs uses its shard: one kernel worker per
shard, other CPUs sending it messages (as Barrelfish); the shard handed to
whichever CPU handles an exit; one physical CPU for each VM's kernel work;
or one CPU until milestone 6. How a grant or revocation reaches another
VM's shard: a request that VM's kernel code applies in its own mm, or a
temporary mapping, which gives up DESIGN.md §1's rule that a bug while
handling one VM never stores into another VM's shard directly. Are vCPUs
pinned or scheduled?

### Q8. Base guest

Craig: "linux abi written in honk (with just what's needed for target
apps) unless it's stupidly easy to bring up linux directly - do research
here". The research is [BASE-GUEST.md](BASE-GUEST.md); whether that counts
as stupidly easy is his call. Also open: are its devices emulated virtio, or
passed through behind the IOMMU; which userland; and must it be built from
source inside the system?

### Q9. Self-hosting

How the base guest tests a kernel it built: nested virtualization exposed
to it, so QEMU with KVM runs inside; QEMU's TCG inside it; or a handover
with rollback (Q4) as the test. Is the objective met on real hardware, or
under QEMU with KVM on a development host (whose memory, 30 GB on the host
of 2026-12, bounds the base guest's)?

### Q12. Grants and revocation

What may a VM be granted (dedicated cores or time slices, physically
contiguous memory, interrupt vectors); may it read which physical
resources it holds; and what deadline does a holder get to return a
revoked resource before it is ejected (Q7)?

### Q13. Checking and committing a handover

1. Beyond the `KernelUpdate` capability, what checks a new image before
   the handover: a signature, a proof artifact the old kernel checks, or
   nothing more?
2. When the global move fails (HANDOVER.md), does every VM stay on the old
   image? When a VM's move fails, is that VM stopped, left on the old
   image, or is the whole handover rolled back? Does a rejected module get
   repaired, or only rejected?
3. When does a handover commit, so the old image and its state are freed:
   once every VM has moved, after a probation period, or when the VM that
   asked for it says so? What else rolls it back: a watchdog, the asking
   VM, or both?

### Q14. Library OSes

Does a library OS run in a VM, as Honk code beside the kernel, or both?
