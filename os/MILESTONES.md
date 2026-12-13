# Milestones

For [DESIGN.md](DESIGN.md); questions are in [QUESTIONS.md](QUESTIONS.md).

Each ends in a QEMU acceptance run (memory cap, timeout, debug-exit status,
serial console); from milestone 2 kernel logic also gets `honki` tests.
QEMU and OVMF, its UEFI firmware, run on the development host from
Ubuntu's packages unpacked under `target/`, with no system install.

The [hypervisor slice](hv/README.md) covers most of milestones 1 and 3:
Honk boots under UEFI and handles SVM exits. Its guest is Linux, booted
to a shell with no disk or network, ahead of milestone 5 but with none of
that milestone's delegation. It takes stand-ins for the
`freestanding-target`, `hardware-entry-points` and `address-to-reference`
gaps, handles host faults in C rather than Honk, and skips milestone 2
and the verification the design requires.

1. **Boot**: the UEFI shim starts Honk code, which writes "hello" to serial
   and exits QEMU with a chosen status; a deliberate fault reaches a Honk
   exception handler. One CPU.
2. **Memory and interrupts**: frames from the firmware's map into the
   global shard; kernel page tables and a per-mm layout; data stacks placed
   by the kernel; a timer interrupt handled in Honk.
3. **First guest**: under SVM, a guest of a few instructions (port writes,
   then halt) in its own shard and mm; its exits handled, its output
   checked.
4. **Handover**: a guest counting on a port keeps counting across a
   handover into the same image, then a second build, and back by
   rollback; each blackout of each VM, measured under KVM, lasts under
   1 ms, flat from 1 to 20 VMs and across guest memory sizes, for guests
   making no exit that needs a global change; the degraded span and each
   VM's total stalled time in it are reported.
5. **Delegation, service VMs and the base guest**: grants, revocation and
   ejection for frames and devices behind the emulated IOMMU; a storage
   service VM backing an application OS's disk; the base guest boots with
   disk, network and console, and survives a handover.
6. **Several CPUs**: VMs whose vCPUs run on several CPUs, the VMX handler
   of `Vcpu`, and the isolation invariant proved.
7. **Workloads**: in the base guest, cargo builds honk0, honkc builds
   itself, and the agent CLI runs against its network API.
8. **Self-hosting**: the base guest builds the kernel and itself, tests the
   kernel, and hands the system over to it while staying up.

Answers each milestone needs: 1, `privileged-instructions`,
`freestanding-target` and `hardware-entry-points` (the M1 gaps in
[GAPS.md](GAPS.md)); 2, `address-to-reference`; 4, Craig's view of [HANDOVER.md](HANDOVER.md) and
Q13; 5, Q8 and Q12; 6, Q6, `handler-storage-between-threads`, and an
Intel host with nested KVM or real hardware for VMX; 8, Q9.
