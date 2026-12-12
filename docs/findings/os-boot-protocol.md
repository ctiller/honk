# How is the kernel loaded?

`os/DESIGN.md` §1 leaves the boot shim's entry open. Options:

* **Multiboot (v1)**: QEMU's `-kernel` loads it directly; the CPU arrives
  in 32-bit protected mode, so the shim builds page tables and enters long
  mode. A 64-bit ELF kernel needs the header's address fields or a 32-bit
  wrapper for QEMU's loader. GRUB loads it on real machines.
* **PVH** (an ELF note): QEMU's `-kernel` also loads it, 32-bit entry as
  above; Xen and Firecracker-style monitors use it.
* **UEFI application** (a PE image; firmware such as OVMF under QEMU): the
  CPU arrives in long mode with a memory map, but the image must be PE, which
  honkc does not write (its `X86` target writes ELF `.o`,
  `docs/design/05.6-targets-and-shaders.md`).
* **Limine protocol**: long mode with a memory map and higher-half mapping,
  through a third-party loader.

The handover (`os/DESIGN.md` §3) enters a new kernel without any loader, so
the kernel also needs its own entry from a previous kernel; the choice above
is for the first boot. Which protocol?
