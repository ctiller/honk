# Which ISA and virtualization extension does the hypervisor target?

`os/DESIGN.md` §1 is written against what these share; milestone 1 needs
one, since it fixes the boot shim and the privileged instructions.

* **x86-64 SVM (AMD)**: the VM control block is ordinary memory. QEMU's
  TCG emulates SVM, and this build machine (AMD, `kvm_amd`
  nested=1, `/dev/kvm` usable) runs it under KVM too.
* **x86-64 VMX (Intel)**: the VMCS is opaque (`VMREAD`/`VMWRITE`, and
  `VMCLEAR` before a handover). TCG does not emulate VMX, so it needs an
  Intel host with nested KVM; none is here.
* **Both x86-64 extensions** behind one `Vcpu` capability (two handlers).
* **AArch64 EL2**: honkc already has an `Aarch64` target
  (`docs/design/05.6-targets-and-shaders.md`); QEMU's TCG emulates EL2
  (`-M virt,virtualization=on`), but only slowly on this x86 host.

QEMU itself is not installed here (`qemu-system-x86` 10.1 is available).
Which one, or which first?
