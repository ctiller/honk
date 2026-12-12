# A hypervisor OS in Honk: design proposal

Status: proposal for review. The OS is its own project, written in
Honk. From Craig:

* A small hypervisor built for VMs.
* Exokernel-style delegation: the kernel multiplexes and protects hardware,
  and guests and library OSes get direct access to what they are delegated.
* Serializable state, so the host boots a new kernel without restarting its
  VMs (a **handover**). His stated ideal: an O(1) handover under 1 ms that
  VMs do not notice. Whether that is a bound or a target, and what may be
  traded for it, is Q4; this design aims at it.
* Shard things: a separate address space (mm) per VM in the kernel, to
  isolate its state across a handover.
* A base guest, compatible with the Linux ABI, that runs the coding-agent
  CLI Craig works with, the Rust toolchain and honkc.
* The objective: the kernel and the guest are developed within the system.

Everything else is proposed. Each choice with real alternatives is a
question in [QUESTIONS.md](QUESTIONS.md) (Q1 to Q10), named where it
arises. What Honk and honkc lack is in [GAPS.md](GAPS.md); gaps in the
language itself are findings, named here by their file in `docs/findings/`.

## 1. Architecture

Three layers:

1. **Boot shim**: the instructions Honk cannot express (entry from the
   loader, a first stack, long mode if needed), then a call into Honk
   (Q2).
2. **Kernel**, in Honk: owns the physical resources (frames, CPUs,
   interrupt vectors, devices, IOMMU domains, time), records who holds each,
   and programs the hardware that protects a holding: nested page tables,
   IOMMU and interrupt-remap tables, intercept bitmaps. It runs on VM exits,
   interrupts and handover only.
3. **Delegatees**: guests in VMs, and library OSes, using what they hold
   without the kernel: memory through nested paging, devices through the
   IOMMU, interrupts posted where the hardware can. Where exit handling and
   device emulation run, and whether a library OS runs in a VM or beside
   the kernel, is Q3. Below, a delegatee is a VM.

The ISA and extension (x86-64 VMX, SVM, both, or AArch64 EL2) are Q1; the
design uses what they share: a control block per vCPU, nested paging, an
IOMMU, exits.

### Shards

Kernel state is split so that nothing global grows with the VMs, unless
Q10 lets the global shard grow:

* The **global shard** is small: the CPU table, the shard directory, and
  who owns each device and frame *range* (one VM, or the kernel).
* A **VM shard** holds all of one VM: its records (`Vm`, `Vcpu`, `Grant`,
  device state), its control blocks, nested page tables, IOMMU domain
  tables, posted-interrupt descriptors and intercept bitmaps, and the data
  stacks of the kernel code that handles its exits. It lives in frames
  charged to that VM.
* **One mm per VM.** Kernel code handling VM X's exit runs in X's kernel
  address space, where X's shard is mapped at a fixed virtual base and the
  global shard and kernel image beside it; no other shard is mapped. A bug
  while handling X can store into X's shard, the global shard, and the
  kernel's scratch (below), but never another VM's shard directly; X's
  shard holds X's nested page and IOMMU tables, which can name any frame,
  so isolation also rests on the code writing them (the invariant below).
  A switch writes the page-table base; with PCID it flushes nothing,
  without it (as on the AMD host of Q1) only the per-VM, non-global part.
* **Kernel scratch**: the image's writable data (`atomic` globals) and each
  CPU's stacks and thread-local storage, started afresh by a handover, so
  nothing that must survive lives there.
* Records refer to each other within a shard by index types and
  pool-relative references (language §3.9, §3.11), and across shards by ID,
  so each shard stands on its own.

### Honk's shape, applied

* **Hardware behind capabilities.** Each privileged operation is a `fn`
  member of a capability (`Cpu`, `PhysMem`, `Vcpu`, `Iommu`, `Pci`, ...).
  The bare-metal handler executes it and a model handler simulates it
  (effects §3.5), so kernel logic runs in `honki` and hosted tests, and a
  row says which hardware a function can touch. Whether instructions and
  device registers are capability members or builtins is open in
  `privileged-instructions` and `address-to-reference`.
* **State in handler storage.** Honk's only mutable globals, `atomic` ones
  (language §11.1), are kernel scratch, so a shard is the storage of the
  handlers the kernel installs for it. How that storage survives the
  kernel image that made it is `storage-outliving-program`, and how it
  moves between processors `handler-storage-between-threads`.
* **Failed checks**: what an unhandled `Abort` or stack overflow does in
  the kernel is Q7.
* **Two kinds of protection.** Capabilities protect *code* at compile
  time; per-VM mms and hardware tables protect *resources* at run time. The
  isolation invariant (nothing held by two VMs unless granted shared;
  hardware tables agree with shards) is an `invariant` to prove (proofs §4).

## 2. Delegation

In Aegis's terms:

* **Secure binding**: a delegation writes a `Grant` in the holder's shard
  and the hardware entries derived from it (nested page-table entries, an
  IOMMU domain entry and BAR mappings, an interrupt-remap entry). The kernel
  is then off the guest's path to the resource.
* **Visible revocation**: the kernel asks the holder to return a resource
  (a virtual interrupt) and after a deadline takes it, flushing TLBs and
  IOTLBs.

What a VM may be granted (cores or time slices, contiguity, vectors),
whether it may read what it holds, and the revocation deadline are Q3. A
grant or revocation started while handling one VM changes another VM's
shard, which §1 does not map there; how that change reaches it is Q6.

## 3. Handover

To aim at the ideal, the pause does no work proportional to VMs or memory,
and here neither does the work before it (Q4):

* **State is always in handover form.** Nothing is serialized in the
  pause: every shard already lies in place in a format the next kernel
  reads (Q5), and the handover passes one physical address, the global
  shard's.
* **Hardware tables stay live**: nested page, IOMMU and interrupt-remap
  tables, control blocks and posted-interrupt descriptors stay in place
  and in use (rebuilding them is O(memory)). Devices keep DMA and
  interrupts going, as no generic way pauses a device a guest drives;
  interrupts in the pause wait in posted-interrupt descriptors where the
  hardware posts them, else pending and masked in each CPU's interrupt
  controller until the new kernel delivers them.
* **Slow work comes first.** While VMs run, the old kernel loads and checks
  the new image and maps it at a second kernel slot. Every mm shares the
  kernel region's page tables, so that mapping is made once, not per VM.

Sequence:

1. **Prepare** (VMs running): load, check and map the new image once.
2. **Pause**: an IPI makes every CPU exit its guest, store the vCPU state
   held in registers (`VMCLEAR` where the VMCS is opaque), and jump to the
   new image's per-CPU entry with the global shard's address, all in
   parallel; no CPU is reset through INIT/SIPI.
3. **Adopt**: each CPU maps the global shard and resumes the vCPU it was
   running, adopting that VM's shard. A VM not running at the pause is
   adopted when it is next scheduled. Each CPU's work is constant.

A shard the new kernel rejects affects its VM alone. Guest time, the
image's source and checking, and fallback are Q4.

## 4. Base guest and self-hosting

The base guest is the development machine, so its workloads set its needs.
The agent CLI is a dynamically linked x86-64 glibc ELF using a network API;
cargo, rustc and honkc spawn processes and link through `cc`
(`honkc/driver/stage_tool.honk`). So the guest needs the x86-64 Linux
system-call ABI with glibc's loader, processes and threads, a persistent
filesystem, network egress, a terminal, several vCPUs and memory for a
honkc self-build. What it is (Linux, a Linux-ABI library OS in Honk, or the
first then the second) and where its devices come from is Q8.

Self-hosting closes the loop: the base guest builds a kernel, tests it,
and hands the running system over to it, surviving the handover (§3), so it
needs the right to request a handover and supply the image. How it tests a
kernel, and on what machine, is Q9.

## 5. Milestones

Each ends in a QEMU acceptance run (memory cap, timeout, debug-exit status,
serial console); from milestone 2 kernel logic also gets `honki` tests.

1. **Boot**: Honk code writes "hello" to serial and exits QEMU with a chosen
   status; a deliberate fault reaches a Honk exception handler. One CPU.
2. **Memory and interrupts**: frames from the loader's map into the global
   shard; kernel page tables and a per-mm layout; data stacks placed by the
   kernel; a timer interrupt handled in Honk.
3. **First guest**: a guest of a few instructions (port writes, then halt)
   in its own shard and mm; its exits handled, its output checked.
4. **Handover**: a guest counting on a port keeps counting across a
   handover into the same image, then a second build; the pause, measured
   under KVM, stays flat from 1 to 20 VMs and across guest memory sizes.
5. **Delegation and the base guest**: grants and revocation for frames and
   devices behind the emulated IOMMU; the base guest boots with disk,
   network and console, and survives a handover.
6. **Several CPUs and VMs**, and the isolation invariant proved.
7. **Workloads**: in the base guest, cargo builds honk0, honkc builds
   itself, and the agent CLI runs against its network API.
8. **Self-hosting**: the base guest builds the kernel and itself, tests the
   kernel, and hands the system over to it while staying up.

Answers each milestone needs: 1, Q1, Q2, Q7, `privileged-instructions`,
`freestanding-target` and `hardware-entry-points` (the M1 gaps in
[GAPS.md](GAPS.md)); 2, Q10 and `address-to-reference`; 3, Q3; 4, Q4, Q5 and
`storage-outliving-program`; 5, Q3 and Q8; 6, Q6 and
`handler-storage-between-threads`; 8, Q9.

## 6. Prior art

Aegis and ExOS; NOVA and seL4 (exits outside the kernel); Barrelfish;
Xen Live Update and Kexec HandOver; gVisor and WSL 1.
