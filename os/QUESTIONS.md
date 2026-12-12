# Open design questions

Choices [DESIGN.md](DESIGN.md) leaves to Craig, each with its options.
Gaps in Honk itself are findings in `docs/findings/` instead (GAPS.md).

## Q1. Virtualization target

The ISA and extension; milestone 1 needs one.

* **x86-64 SVM**: control block in ordinary memory; QEMU's TCG emulates it,
  and the development host of 2026-12 (AMD, `kvm_amd` nested=1) runs it
  under KVM.
* **x86-64 VMX**: opaque VMCS (`VMREAD`, `VMWRITE`, `VMCLEAR`); TCG does not
  emulate it, so it needs an Intel host with nested KVM.
* **Both**, behind one `Vcpu` capability.
* **AArch64 EL2**: honkc has an `Aarch64` target; TCG emulates EL2, slowly
  on this x86 host.

## Q2. Boot protocol

* **Multiboot 1**: QEMU's `-kernel` loads it; 32-bit entry, so the shim
  enters long mode; a 64-bit ELF needs the header's address fields or a
  32-bit wrapper.
* **PVH** ELF note: also `-kernel`, 32-bit entry.
* **UEFI** (OVMF under QEMU): long mode and a memory map, but a PE image,
  which honkc does not write.
* **Limine**: long mode and a higher-half mapping, through a third-party
  loader.

## Q3. Exits, emulation and exposure

Does a library OS run in a VM, or as Honk code beside the kernel? Who
handles exits and emulates devices: the kernel (as KVM); a per-VM
monitor at lower privilege (as NOVA, seL4), costing a privilege switch per
exit; a per-VM monitor in the kernel holding only its VM's capabilities and
running in its VM's mm; or passthrough only, with the kernel handling only
architectural exits. Also: what may a VM be granted (dedicated cores or
time slices, physically contiguous memory, interrupt vectors); may it read
which physical resources it holds; and what deadline does a holder get to
return a revoked resource?

## Q4. Handover

1. Is the O(1), under-1 ms ideal a bound every choice must meet, or a
   target? May a VM take one slower exit after a handover (lazy adoption
   or migration, Q5)? May the preparation before the pause grow with the
   number of VMs (mapping the new image into each mm), or must it not,
   with every mm sharing the kernel region's page tables?
2. Does guest-visible time run through the pause (timers fire up to 1 ms
   late) or is the guest's clock held back?
3. Where does the next image come from (the base guest, a disk, the
   network, the running image for recovery), and what checks it (a
   signature, a proof artifact)?
4. If the new kernel cannot adopt the global shard, does it return to the
   old image, kept mapped until the new one commits?
5. If one VM's shard fails the new kernel's check: stop that VM, leave it
   to the old image's code, or roll the handover back?

## Q5. State evolution

A new kernel cannot convert every shard in the pause. Options: a frozen
in-place format per version, each kernel reading its own and the previous
one; lazy migration of a VM's shard at its first exit (one O(shard) exit
the VM may notice) or in the background; or reserved spare fields only.
Also: must a handover to an older kernel work, and does a failed shard
check reject or repair?

## Q6. Several CPUs

How a VM with vCPUs on several CPUs uses its shard: one kernel worker per
shard, other CPUs sending it messages (as Barrelfish); the shard handed to
whichever CPU handles an exit; one physical CPU for each VM's kernel work;
or one CPU until milestone 6. How a grant or revocation reaches another
VM's shard: a request that VM's kernel code applies in its own mm, or a
temporary mapping, which gives up DESIGN.md §1's rule that a bug while
handling one VM never stores into another VM's shard directly. Are vCPUs
pinned or scheduled?

## Q7. A failed check in the kernel

Halt every CPU after reporting; fail only the VM whose exit was being
handled (the global shard then changes only at the end of an exit); or
report and hand over into a fresh copy of the image. Does stack overflow
follow the same rule?

## Q8. Base guest

What it is: a Linux kernel (full ABI at once; the hypervisor supplies a
boot path, firmware tables and devices); a Linux-ABI library OS in Honk (as
gVisor or WSL 1); or the first, then the second. Its devices: emulated
virtio, or passthrough behind the IOMMU. Which userland, and must it be
built from source inside the system?

## Q9. Self-hosting

How the base guest tests a kernel it built: nested virtualization exposed
to it, so QEMU with KVM runs inside; QEMU's TCG inside it; or a handover
with automatic return to the old image. Is the objective met on real
hardware, or under QEMU with KVM on a development host (whose memory, 30 GB
on the host of 2026-12, bounds the base guest's)?

## Q10. Limits

Is the global shard sized at boot for maximum numbers of CPUs, VMs,
devices and frame ranges, or may it grow while the system runs? Growing
gives up DESIGN.md §1's "nothing global grows with the VMs".

## Q11. Shard representation

Records in handler storage linked by pool-relative references (index types
and checked links, but such a shard reaches a new image only rebuilt:
GAPS.md gap 13), or flat records in memory the boot shim passes to exports
(usable in place by each image if `docs/findings/address-to-reference.md`
lets a foreign caller pass such memory, language §7.11, with links as
plain offsets the kernel checks)? This decides how much the handover
(milestone 4) needs `storage-outliving-program`, and several CPUs
(milestone 6) `handler-storage-between-threads`.
