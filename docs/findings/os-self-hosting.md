# How is a new kernel tested from inside the system it will replace?

`os/DESIGN.md` §4 has the base guest build the kernel and hand the system
over to it. Before that handover the new kernel needs testing, and the
milestones (§5) run under QEMU, as `docs/design/05.6-targets-and-shaders.md`
runs lowered outputs on external runners.

Options for testing inside the base guest:

* **Nested virtualization**: the hypervisor exposes the virtualization
  extension to the base guest, so QEMU with KVM inside it runs the new
  kernel and its own guests at full speed.
* **QEMU's TCG inside the guest**: no nested support needed; slow, and
  under TCG only SVM, not VMX, is emulated (`os-virtualization-target`).
* **Test by handover**: hand over into the new kernel with automatic return
  to the old image on failure (`os-handover-scope`).

Also: is the objective met on real hardware, or under QEMU with KVM on a
development host (this one has 30 GB of memory, which bounds the base
guest's)?
