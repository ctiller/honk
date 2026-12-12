# A hypervisor OS in Honk: design proposal

Status: proposal for review. Craig's brief fixes three points: a small
hypervisor built for VMs; state that serializes, so the host can boot a new
kernel without restarting its VMs; and exokernel-style delegation, where the
kernel multiplexes and protects hardware and the delegatees use what they are
given directly. Everything else here is proposed, and every choice with real
alternatives is an open finding (`docs/findings/os-*.md`), named where it
arises. What Honk and honkc lack for this is in [GAPS.md](GAPS.md).

## 1. Architecture

Three layers:

1. **Boot shim**: the few dozen instructions Honk cannot express (entry from
   the loader, a first stack, long mode if the loader leaves the CPU
   elsewhere), then a call into Honk. How the loader starts it is
   `os-boot-protocol`.
2. **Kernel**, in Honk: owns the physical resources (memory frames, CPUs,
   interrupt vectors, devices, IOMMU domains, time), records who holds each,
   and programs the hardware protection that makes a holding safe: nested
   page tables, IOMMU tables, interrupt remapping, I/O and MSR intercept
   bitmaps. It runs on VM exits, interrupts and the handover request only.
3. **VMs**, the delegatees. A VM's guest uses what it holds without the
   kernel: its memory through nested paging, its devices through the IOMMU,
   its interrupts posted where the hardware can. Where exit handling and any
   device emulation run (in the kernel, in a per-VM monitor at lower
   privilege, or nowhere, with passthrough only) is
   `os-vmm-placement`; whether anything other than a VM is a delegatee is
   part of the same finding.

The ISA and virtualization extension (x86-64 VMX, x86-64 SVM, both, or
AArch64 EL2) are `os-virtualization-target`. The design below is written
against what all of them share: a VM control block per vCPU, nested paging,
an IOMMU, and exits.

### Honk's shape, applied

* **Hardware behind capabilities.** Each privileged operation is a `fn`
  member of a capability (`Cpu`, `PhysMem`, `Vcpu`, `Iommu`, `Pci`, ...).
  The bare-metal handler executes it; a model handler simulates it, so the
  kernel's logic runs in `honki` and in hosted tests, as a handler stands in
  for the platform in effects §3.5. A function's row then says which
  hardware it can touch.
* **One state value.** Honk has no mutable globals (language §11.1):
  mutable state lives in locals and handler storage. The kernel's state is
  therefore the storage of the handlers its entry installs: pools of flat
  records (`Frame`, `Vm`, `Vcpu`, `Device`, `Grant`) that refer to each
  other by index types and pool-relative references (language §3.9, §3.11).
  `to_bytes` writes each pool as an image and `from_bytes` validates one
  (language §12), with no pointers to fix up.
* **Two kinds of protection.** Capabilities and rows protect *code*: which
  kernel function may issue which operation, fixed at compile time.
  Ownership of *resources* by VMs is run-time data, enforced by the
  hardware structures the kernel derives from the state. The isolation
  invariant (no frame, device or vector held by two VMs unless granted as
  shared, and every hardware table derived from the state) is a Honk
  `invariant` to prove (proofs §4), not only to check.

## 2. Delegation

Exokernel terms, as Aegis used them:

* **Secure binding**: a delegation writes one record (`Grant { resource,
  holder, rights }`) and the hardware entries derived from it: nested
  page-table entries for frames, an IOMMU domain entry and BAR mappings for
  a device, a remap entry for an interrupt. After that the kernel is not on
  the guest's path to the resource.
* **Visible revocation**: the kernel asks the holder to give a resource
  back (a virtual interrupt with a reason), and after a deadline takes it:
  remove the hardware entries, flush TLBs and IOTLBs, then free the record.
* **Exposure**: a VM can read which physical resources it holds (frame
  numbers, device IDs), so a guest that knows it is virtualized can manage
  them itself.

What a VM may be granted (dedicated cores or time slices, physical
contiguity, interrupt vectors), and how much of this the guest sees, is
`os-vmm-placement` and `os-smp-model`.

## 3. Serializable state and kernel handover

A handover replaces the running kernel with a new image and keeps every VM.

Guest memory frames stay in place and are never copied. The state pools
of §1 and each vCPU's architectural state (registers, control-block fields,
pending events, timer deadlines) are serialized. The hardware tables
(kernel and nested page tables, IOMMU and interrupt-remap tables, intercept
bitmaps) are either rebuilt from the image or adopted live; which, given
passthrough DMA during the jump and the bound on VM pause time, is
`os-handover-scope`.

Sequence:

1. **Quiesce**: every CPU takes its vCPU out of guest mode and reaches a
   handover point; devices keep running.
2. **Save**: each vCPU's state goes into its `Vcpu` record (reading the
   control block, or `VMCLEAR` and `VMREAD` where it is opaque).
3. **Write**: the pools go through `to_bytes` into a handover region of
   reserved frames, and a small fixed header records its location, length,
   format version and checksum.
4. **Jump**: the old kernel loads the new image (where it comes from is
   `os-handover-scope`) and enters it with the header's physical address.
5. **Adopt**: the new kernel brings up its CPUs, reserves the frames the
   image names, validates the image (`from_bytes` for structure, then the
   isolation invariant as a check), rebuilds the hardware tables and
   resumes each vCPU.

A guest sees a pause, as after a long exit. How a kernel reads an image an
older kernel wrote is `os-state-evolution`. A handover into the same image
is also a recovery path: an unhandled `Abort` in the kernel could hand over
instead of halting, which is `os-abort-policy`.

## 4. Milestones

Each milestone ends in an acceptance run under QEMU with a memory cap and a
timeout, the kernel's exit status through QEMU's debug-exit device and its
console on serial. Kernel logic gets `honki` tests over the model handlers
from milestone 2 on.

1. **Boot**: QEMU loads the image; Honk code writes "hello" to the serial
   port and exits QEMU with a chosen status; a deliberate fault reaches a
   Honk exception handler that reports the vector. Single CPU.
2. **Memory and interrupts**: the loader's memory map becomes the `Frame`
   pool; kernel page tables; data stacks placed by the kernel; a timer
   interrupt handled in Honk.
3. **First guest**: virtualization enabled; a guest of a few instructions
   (port writes, then halt) runs in its own nested address space; its exits
   are handled and its output checked.
4. **Handover**: a guest counting on a port keeps counting across a
   handover into the same kernel image; the count shows no restart. Then
   into a second build of the kernel.
5. **Delegation**: grants and revocation for frames and a passthrough
   device behind the emulated IOMMU; a Linux guest boots.
6. **Several CPUs and VMs**, and the isolation invariant proved.

Milestone 1 needs the gaps marked M1 in [GAPS.md](GAPS.md) and the answers
to `os-boot-protocol`, `os-virtualization-target` (it fixes the ISA),
`os-privileged-instructions`, `os-freestanding-target` and
`os-interrupt-entry`.

## 5. Prior art

Aegis and ExOS (secure bindings, visible revocation); NOVA and seL4's VMMs
(exit handling outside the kernel); Barrelfish (a kernel per core, messages
between them, as Honk's share-nothing workers suggest); Xen Live Update and
Linux's Kexec HandOver (a kernel replaced under running VMs or preserved
memory).
