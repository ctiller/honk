# What is the base guest, and where do its devices come from?

`os/DESIGN.md` §4 requires a base guest with the x86-64 Linux ABI that runs
glibc programs, cargo, rustc and honkc (which links through `cc`, per
`honkc/driver/stage_tool.honk` and `docs/design/07.1-commands.md`), with
disk, network egress and a console.

What the guest is:

* **A Linux kernel** as the guest's OS: full ABI at once; the hypervisor
  supplies a Linux boot path, guest ACPI or device tables, and devices.
* **A Linux-ABI library OS in Honk** (as gVisor or WSL 1): the system calls
  these programs use, written in Honk; the largest piece of work here.
* **Linux first, then the Honk library OS** replacing it.

Its devices:

* **Emulated paravirtual devices** (virtio disk, network, console),
  emulated where `os-vmm-placement` puts exit handling.
* **Passthrough** of a real disk controller and NIC behind the IOMMU.

Also: which distribution or userland, and must it be built from source
inside the system?
