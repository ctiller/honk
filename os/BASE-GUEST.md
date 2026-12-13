# Base guest: Linux, or a Linux ABI in Honk

Craig (Q8, 2026-12-13): "linux abi written in honk (with just what's
needed for target apps) unless it's stupidly easy to bring up linux
directly - do research here". This is that research; the call is his.

## What the workloads use

Measured on the development host on 2026-12-13 with `strace -f -c`
(each run capped), counting distinct system calls:

| Run | Distinct calls |
| --- | --- |
| the agent CLI, `--version` (startup only) | 39 |
| `cargo build --offline` of a new crate (rustc, `cc`, linker) | 66 |
| honkc building `tests/threads/codegen_threads.honk` | 44 |
| the program it built | 26 |
| bash running `git status`, `ls`, `grep`, `rg` | 50 |
| union | 77 |

Not measured: the CLI's API traffic and its interactive terminal. The CLI
is a dynamically linked glibc ELF, and its tools run bash, git, ripgrep and
the build tools as child processes, so the guest runs a general userland.
Of the socket calls, the 77 include only `socketpair` and `recvfrom`; the
API traffic adds at least `socket` and `connect`, and the terminal needs
`ioctl` on a pty.
TLS and DNS run in user space; TCP/IP does not.

## A Linux ABI in Honk

What it implements, for these workloads only:

* processes and threads: `clone`, `clone3`, `execve`, `wait4`, `futex`,
  an ELF loader handing over to glibc's `ld.so`;
* memory: `mmap`, `mprotect`, `madvise`, `brk`, with demand paging;
* signals: `rt_sigaction`, `rt_sigprocmask`, `sigaltstack`, `tgkill`;
* files on a persistent filesystem: `openat`, `statx`, `getdents64`,
  `rename`, `unlinkat`, `flock`, `utimensat`, `/proc/self` and `/dev`
  entries;
* pipes, `epoll`, `eventfd`, `poll`;
* a TCP/IP stack, a NIC driver (virtio-net) and sockets;
* ptys and termios.

The closest prior art, gVisor, is a user-space kernel in Go with its own
network stack (netstack). It is regression-tested against Node.js and
other runtimes, and its own syscall table marks some calls partial or
unimplemented. The Honk version also meets the kernel's Honk gaps again at guest
privilege (GAPS.md gap 16).

## Linux directly

What the hypervisor supplies, as in Firecracker and QEMU's `microvm` (a
machine "without PCI nor ACPI"):

* **Boot**: load a `bzImage` and fill `boot_params` (the "zero page": e820
  memory map, command line), then enter its 64-bit entry in long mode with
  `RSI` pointing at it. No firmware is involved, and VMMs written in Rust do
  exactly this. An MP table gives several vCPUs (Firecracker writes one,
  `src/vmm/src/arch/x86_64/mptable.rs`).
* **CPU**: a CPUID and MSR policy.
* **Interrupts and time**: a local APIC (AMD AVIC, Intel APICv, or exits),
  an IOAPIC, and a clock: the TSC with a known rate, or a paravirtual clock.
* **Devices**: an 8250 serial console and `virtio-mmio` block, net, vsock
  and console devices, declared on the kernel command line. Firecracker
  has six emulated devices and quotes under 125 ms to boot.

Linux is built from source with a small configuration. If the base guest's
devices are virtio (Q8), their back ends are needed under either option.

## Comparison

The Honk ABI is a library OS: processes, memory, signals, a filesystem, a
network stack, ptys, about 80 calls plus their semantics, all new. Linux
directly costs the hypervisor a boot loader of a few structures, an
interrupt controller, a clock, CPUID policy and a UART, beyond the device
back ends both need. By this research Linux directly is the much smaller
job.

Sources: [Firecracker FAQ](https://raw.githubusercontent.com/firecracker-microvm/firecracker/main/FAQ.md),
[Firecracker design](https://raw.githubusercontent.com/firecracker-microvm/firecracker/main/docs/design.md),
[QEMU microvm](https://qemu.googlesource.com/qemu/+/refs/tags/v5.2.0-rc0/docs/microvm.rst),
[gVisor compatibility](https://gvisor.dev/docs/user_guide/compatibility/),
[a Rust VMM's 64-bit boot setup](https://docs.rs/crate/ktstr/0.16.0/source/src/vmm/x86_64/boot.rs),
and Linux's `Documentation/arch/x86/boot.rst`.
