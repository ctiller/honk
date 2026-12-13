# The hypervisor slice

A vertical slice through [DESIGN.md](../DESIGN.md): a UEFI shim starts a
Honk hypervisor, and the hypervisor boots an unmodified Linux kernel under
AMD SVM to a busybox shell. Craig asked for it on 2026-12-13: "bring up the
hypervisor and linux booting". Where the language had no answer, the
slice took a stand-in and logged a finding:

* [kernel-runtime-stand-in](../../docs/findings/kernel-runtime-stand-in.md)
* [hardware-memory-stand-in](../../docs/findings/hardware-memory-stand-in.md)
* [hardware-entry-stand-in](../../docs/findings/hardware-entry-stand-in.md)

## Running it

```sh
HC=<honkc binary> os/hv/build.sh
KERNEL=<a bzImage> os/hv/run.sh
```

`run.sh` needs QEMU with KVM on an AMD host with nested SVM, OVMF, and a
static busybox. Both scripts list their variables. The guest's `/init`
([tools/init](tools/init)) prints what it sees, sleeps a second on the
emulated timer, and writes 0x2a to port 0xf4. The hypervisor stops on
that write, so QEMU exits 85. With Ubuntu's 6.17 kernel, `/init` starts
about 0.9 s into guest time, and the whole run takes about 45,000 exits.

## What runs where

* [shim/](shim/) (C, assembly): loads `vmlinuz` and `initrd` from the boot
  volume, takes memory, leaves boot services, and sets up the host CPU:
  interrupt table, x2APIC TSC-deadline timer, SVM. It holds the externs of
  [hw.honk](hw.honk), including VMRUN.
* [krt/](krt/) (C): the runtime honkc's C links to, over a fixed pool.
* Honk: [main.honk](main.honk) builds nested paging and the permission
  maps ([vmcb.honk](vmcb.honk)) and loads Linux by its 64-bit boot
  protocol ([linux.honk](linux.honk)). It then runs the exit loop
  ([exits.honk](exits.honk)): CPUID filtered, MSR writes mostly dropped,
  port I/O, HLT, and interrupts offered through V_IRQ. The guest's devices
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
  hardware it is not given. INVD is intercepted and skipped. Addresses outside its memory map to one
  scratch page (Linux reads AMD's FCH at 0xfed80000).
* The privileged instructions sit in C and assembly stubs behind ordinary
  `extern fn`s performing `Foreign` ([hw.honk](hw.honk)): the first route
  of [privileged-instructions](../../docs/findings/privileged-instructions.md),
  without its trusted `/ {}` row. Language §7.10 already allows that, so
  it needs no stand-in.
* The guest's XCR0 (XSETBV is not intercepted) stays in the CPU while the
  host runs; the host uses no vector registers, so nothing depends on it.
* Ubuntu's kernel boots with `acpi=off noapic nolapic`: the guest has no
  APIC, ACPI, PCI or virtio, so no disk or network (milestone 5).
