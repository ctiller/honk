# Stand-in: hardware memory reaches Honk as export slices

Open: `docs/findings/address-to-reference.md`. The hypervisor slice took
its Q1 route, the only one the language has today, for Craig's audit.

* The UEFI shim (`os/hv/shim/main.c`) allocates guest memory, the VMCB and
  the nested-paging and permission-map pages. It passes them to
  export fn hv_run as `u8[:]` with their physical addresses beside them
  (`docs/design/language/07.11-c-exports.md` allows slice parameters).
  Honk reads and writes them byte-wise (`os/hv/mem.honk`).
* That is sound here only because nothing else touches the memory while
  Honk does. There is one vCPU, and the guest is stopped whenever the
  hypervisor runs. The CPU reads and writes the VMCB, guest memory and
  nested tables only inside `hw_vmrun`, which takes all three as writable
  slices so no caller may assume them unchanged across it. So no volatile
  access or ordering was needed (its Q3 and Q4). A guest on another CPU,
  or device DMA, would need them.
* Physical addresses are plain `u64` the shim passes in. Nothing ties an
  address to its slice (its Q2), and nothing checks 4 KiB alignment (its
  Q5); the shim allocates whole pages.

Does the export route stay the answer for a kernel, with this
single-writer condition written down, or does Q2 need a language form?

Craig, 2026-12-14: a capability whose handler maps a physical range and
returns a slice tied to its address (`address-to-reference.md` Q2).

Superseded: memory is mapped through `std.phys`
(`docs/findings/phys-mem.md`); hv_run and hw_vmrun were removed.
