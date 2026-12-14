# The hypervisor slice

A vertical slice through [DESIGN.md](../DESIGN.md): a UEFI shim starts a
Honk hypervisor, and the hypervisor boots an unmodified Linux kernel under
AMD SVM to a busybox shell. Craig asked for it on 2026-12-13: "bring up the
hypervisor and linux booting". It uses the language forms honkc gained for
his answers of 2026-12-14, each logged for audit:

* [freestanding-mode](../../docs/findings/freestanding-mode.md): honkc
  builds the hypervisor and its runtime as one C unit.
* [trap-fn](../../docs/findings/trap-fn.md): VM exits, the host's timer
  and host exceptions enter the hypervisor as `trap fn`s.
* [phys-mem](../../docs/findings/phys-mem.md): memory the shim set aside
  is mapped through `phys::PhysMem` by physical address.
* [data-stack-capacity-check](../../docs/findings/data-stack-capacity-check.md):
  a data stack's exhaustion fails `Check::capacity`.

## Running it

```sh
HC=<honkc binary> CC=<clang> os/hv/build.sh
KERNEL=<a bzImage> os/hv/run.sh
```

`build.sh` needs clang with the x86_64 Windows target and lld-link.
`run.sh` needs QEMU with KVM on an AMD host with nested SVM, OVMF, a
static busybox and python3. Both scripts list their variables. The guest's `/init`
([tools/init](tools/init)) prints what it sees, sleeps a second on the
emulated timer, and writes 0x2a to port 0xf4. The hypervisor stops on
that write, so QEMU exits 85. With Ubuntu's 6.17 kernel, `/init` starts
about 0.9 s into guest time (later on a loaded host), and the whole run
takes 47,000 to 50,000 exits.
`INIT=os/hv/tools/init-spin` boots a guest that spins forever while a
background timer reports success: it ends only if the host's timer takes
the CPU back.

## What runs where

* [shim/](shim/) (C, assembly): loads `vmlinuz` and `initrd` from the boot
  volume, takes memory, leaves boot services, and sets up the host CPU:
  interrupt table, x2APIC TSC-deadline timer, SVM. It holds the externs of
  [hw.honk](hw.honk), the VMRUN loop, and the interrupt and exception stubs
  that enter the trap fns.
* Honk: [main.honk](main.honk)'s export `hv_boot` builds nested paging
  and the permission maps ([vmcb.honk](vmcb.honk)) and loads Linux by its
  64-bit boot protocol ([linux.honk](linux.honk)). Its trap fn `hv_exit`
  handles each exit ([exits.honk](exits.honk)): CPUID filtered, MSR writes
  mostly dropped, port I/O, HLT, and interrupts offered through V_IRQ.
  Between entries the hypervisor's state is its `to_bytes` image in the
  shim's state pages. The guest's devices
  are an 8259 pair ([pic.honk](pic.honk)), an 8254 ([pit.honk](pit.honk)),
  a 16550A on the host's serial port ([uart.honk](uart.honk)), and a clock
  ([ports.honk](ports.honk)).

## Where it departs from the design

* It is not `verified(proven)`. Checks run, and a failed one stops the
  machine, which the design forbids.
* There is one CPU and one VM: no shards, no handover, no IOMMU.
  Firmware's identity page tables stay in use, and the host keeps no frame
  allocator.
* The guest reads host MSRs directly (writes are intercepted), so it sees
  hardware it is not given. INVD is intercepted and skipped. CPUID leaf 7
  passes through, and Linux warns about a pair of its speculation-control
  bits the nested host reports inconsistently. Addresses outside its memory map to one
  scratch page (Linux reads AMD's FCH at 0xfed80000).
* The privileged instructions sit in C and assembly stubs behind ordinary
  `extern fn`s performing `Foreign` ([hw.honk](hw.honk)): the first route
  of [privileged-instructions](../../docs/findings/privileged-instructions.md),
  without its trusted `/ {}` row. Language §7.10 already allows that.
* It decodes and re-encodes its whole state at every exit, which a
  handover needs but a fast path would not.
* The guest's XCR0 (XSETBV is not intercepted) stays in the CPU while the
  host runs; the host uses no vector registers, so nothing depends on it.
* Ubuntu's kernel boots with `acpi=off noapic nolapic`: the guest has no
  APIC, ACPI, PCI or virtio, so no disk or network (milestone 5).
