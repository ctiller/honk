# A hypervisor OS in Honk: design proposal

Status: proposal for review. The OS is its own project. From Craig:

* A small hypervisor built for VMs.
* Exokernel-style delegation: the kernel multiplexes and protects hardware,
  and guests and library OSes get direct access to what they are delegated.
* Serializable state, so the host boots a new kernel without restarting its
  VMs (a **handover**), with a rollback. The O(1), under-1 ms ideal is a
  target, and it bounds each interval a VM is stopped (Q4, Q10).
* Shard things: a separate address space (mm) per VM in the kernel, to
  isolate its state across a handover.
* A base guest, compatible with the Linux ABI, that runs the coding-agent
  CLI Craig works with, the Rust toolchain and honkc.
* The objective: the kernel and the guest are developed within the system;
  once bootstrapped, the agent runs in a guest and develops the kernel it
  runs on (Q4).

Craig's answers of 2026-12-13 are in [QUESTIONS.md](QUESTIONS.md), quoted,
with the questions still open (Q6, Q8, Q9, Q12 to Q14); they are named where
they apply. Everything else is proposed. What Honk and honkc lack is in
[GAPS.md](GAPS.md); gaps in the language itself are findings, named here by
their file in `docs/findings/`.

## 1. Architecture

Three layers:

1. **Boot shim**: a UEFI application (Q2). It takes the firmware's memory
   map and ACPI tables, leaves boot services, sets up long-mode page tables
   and a first stack, and calls into Honk. UEFI calls use the Microsoft x64
   convention and UEFI loads PE images, neither of which honkc's native
   x64 path produces (GAPS.md gaps 3 and 11), so the shim is assembly or C.
2. **Kernel**, in Honk: owns the physical resources (frames, CPUs,
   interrupt vectors, devices, IOMMU domains, time), records who holds each,
   and programs the hardware that protects a holding: nested page tables,
   IOMMU and interrupt-remap tables, intercept bitmaps. It runs on VM exits,
   interrupts and handover only.
3. **VMs**, using what they hold without the kernel: memory through nested
   paging, devices through the IOMMU, interrupts posted where the hardware
   can. Most application OSes are completely isolated, seeing only virtual
   devices. Some VMs see physical hardware (Q3), such as **service VMs**
   that drive it directly: a GPU OS, and one or more storage OSes.
   Proposed: service VMs back isolated VMs' virtio devices through shared
   memory they are granted, as Xen's driver domains do. Whether a library OS runs in a VM
   or as Honk code beside the kernel is Q14.

The `Vcpu` capability has handlers for x86-64 SVM and VMX (Q1); the design
uses what they share: a control block per vCPU, nested paging, an IOMMU,
exits. SVM comes first, as the development host is AMD.

### Exits

Tiered (Q3), by the exit and the VM's isolation level:

1. Kernel code in the VM's own mm handles an exit that touches only that
   VM's shard.
2. It escalates to global kernel code when the exit needs the global shard
   (frames, CPUs, another VM).
3. A monitor at lower privilege handles exits whose emulation is large, for
   VMs at a stronger isolation level, at the cost of a privilege switch
   each way. Proposed: one monitor per VM, at ring 3 in host mode, in an
   address space holding only that VM's emulation state.

Which exits go to which tier at each level is settled per device as each
is built.

### Shards

* The **global shard**: the CPU table, the shard directory, and who owns
  each device and frame *range* (one VM, or the kernel). VMs start while
  the system runs, so it grows (Q10, as read); a handover moves it in a window
  ([HANDOVER.md](HANDOVER.md)) whose length grows with it.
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
  A switch writes the page-table base; with PCID it flushes nothing, else
  (as on the development host) only the per-VM, non-global part.
* **Kernel scratch**: the image's writable data (`atomic` globals) and each
  CPU's stacks and thread-local storage, started afresh by a handover, so
  nothing that must survive lives there.
* **Representation** (Q11): the next image rebuilds state by running a
  program ([HANDOVER.md](HANDOVER.md)), never reading the last image's records, so each image
  chooses its own. Proposed: records linked by index types and
  pool-relative references (language §3.9, §3.11) within a shard, and by ID
  across shards. Tables in hardware formats lie in frames at physical
  addresses and stay in place across a handover.

### Honk's shape, applied

* **Hardware behind capabilities.** Each privileged operation is a `fn`
  member of a capability (`Cpu`, `PhysMem`, `Vcpu`, `Iommu`, `Pci`, ...).
  The bare-metal handler executes it and a model handler simulates it
  (effects §3.5), so kernel logic runs in `honki` and hosted tests, and a
  row says which hardware a function can touch. Whether instructions and
  device registers are capability members or builtins is open in
  `privileged-instructions` and `address-to-reference`.
* **Where state lives.** Honk's only mutable globals, `atomic` ones
  (language §11.1), are kernel scratch, and handler storage lasts for its
  `with` region (effects §3.7), while the kernel is entered afresh on each
  exit and interrupt. Whether such an entry reaches storage a running
  `with` region holds is `hardware-entry-points`; the alternative, records
  in memory the boot shim passes to exports, is `address-to-reference`. How
  state moves between processors is `handler-storage-between-threads`.
* **The kernel never fails** (Q7). Every kernel file starts
  `verified(proven);`, every kernel entry point is `verified(abortfree)`,
  and the kernel calls only `proven` code, stdlib included (proofs §4.1):
  every obligation the kernel can reach is proved, `proven` being
  per function, `abortfree` reaching callees; each `Check::stack` is
  removed by a proven depth bound (language §7.8), none handled; and no
  `Abort` escapes. A failing check is then a build error, not a run-time
  path, except in `extern fn`s, which §4.1 takes as `abortfree`: the
  assembly stubs are trusted.
  Data-stack exhaustion is a trap outside `Check` (language §9.3), which
  these properties do not exclude: `data-stack-exhaustion-evidence`.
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
* **Ejection** (Q7): a VM that breaks its contract (keeps a revoked
  resource past its deadline, or exceeds what it was granted) is stopped
  and its resources reclaimed; the kernel carries on.

Service VMs see physical hardware, their devices passed through behind the
IOMMU (Q3). Whether a VM may read which physical resources it holds is
Q12. Recovering a
service VM (Q7) is proposed as a restart from its image, after which its
clients' virtio devices see a device reset and reconnect.

What a VM may be granted and the revocation deadline are Q12. A grant or
revocation started while handling one VM changes another VM's shard, which
§1 does not map there; how that change reaches it is Q6.

## 3. Handover

Proposed in [HANDOVER.md](HANDOVER.md), for Q5: each image writes its
state as a WebAssembly module calling the next image's hooks, VMs move
separately, several at once, and hardware tables and guest memory stay in
place. Each blackout of a VM (an interval with all its vCPUs kept from
running) then lasts under 1 ms, unless all its vCPUs wait for a global
change; HANDOVER.md says when, and how long VMs are degraded.

## 4. Base guest and self-hosting

The base guest is the development machine; its workloads set its needs.
The agent CLI is a dynamically linked x86-64 glibc ELF using a network API,
running bash, git and build tools as child processes; cargo, rustc and
honkc spawn processes and link through `cc`
(`honkc/driver/stage_tool.honk`). So the guest needs the x86-64 Linux
system-call ABI with glibc's loader, processes and threads, a persistent
filesystem, network egress, a terminal, several vCPUs and memory for a
honkc self-build. Whether it is Linux or a Linux ABI in Honk, and whether
its devices are virtio or passed through, is Q8;
[BASE-GUEST.md](BASE-GUEST.md) measures the workloads and compares the two.

Self-hosting closes the loop: the agent, in the base guest, builds a
kernel and hands the running system over to it through `KernelUpdate`,
surviving the handover, with rollback if the new kernel fails. How it
tests a kernel before that, and on what machine, is Q9.

## 5. Milestones

Eight, from booting to self-hosting, each ending in a QEMU acceptance run:
[MILESTONES.md](MILESTONES.md).

## 6. Prior art

Aegis and ExOS; NOVA and seL4 (exits outside the kernel); Xen's driver
domains; Barrelfish; Xen Live Update and Kexec HandOver; Firecracker and
QEMU's `microvm`; gVisor and WSL 1.
