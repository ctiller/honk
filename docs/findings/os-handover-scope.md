# What must a kernel handover preserve, and how fast?

`os/DESIGN.md` §3 keeps guest memory in place, serializes the kernel state
and vCPU state, and rebuilds the rest. Questions:

1. **Devices during handover**: may passthrough devices keep DMA and
   interrupts running (so IOMMU and interrupt-remap tables stay live across
   the jump), or are devices paused first?
2. **Emulated devices and timers**: is their state part of the image, with
   guest-visible time continuing (timers that expire during the pause fire
   late), or is time stepped?
3. **Pause bound**: is there a target for how long a VM may be paused (it
   decides whether nested page tables are rebuilt or kept)?
4. **New kernel source**: where does the next kernel image come from (a
   management VM, a disk, a network fetch, or the previous kernel's own
   image for recovery), and is it verified (signature, or a proof artifact
   per `docs/design/04.3-proof-artifact.md`) before the jump?
5. **Failure**: if the new kernel rejects the image, does it fall back to
   the old kernel (kept in memory until the new one commits)?
