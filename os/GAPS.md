# What a kernel needs that Honk and honkc lack

Read from main at the time of writing, for the design in
[DESIGN.md](DESIGN.md); nothing was built to check it. **M1** marks what
milestone 1 (boot, serial output, an exception handled in Honk) cannot do
without. Each gap names the language finding (`docs/findings/`) or OS
question ([QUESTIONS.md](QUESTIONS.md)) that holds its open choice; one
naming neither is implementation work.

## Output and linking

1. **M1. No build links for bare metal.** The C path runs
   `cc … -pthread … -lm -ldl` (`honkc/driver/stage_tool.honk:440`, `:459-476`); the
   hidden `--backend x64` path links its ELF object with the C runtime's
   object and a C glue unit through `cc`, and libc's start files supply
   `_start` (`honkc/driver/stage_x64.honk:1-5`, `:354-363`). The one static,
   libc-free link is a64's `ld.lld -static` against stubs, for its
   simulator and tests (`honkc/driver/stage_a64.honk`). No freestanding mode
   or flag exists. A kernel needs its object, the boot shim and a kernel
   runtime linked by `ld` with a linker script it controls.
   `docs/findings/freestanding-target.md`.
2. **`lower(p)` lowers only `main` to `HostC`.** Every other program and
   target reports "honkc does not lower … yet"
   (`honkc/driver/lower_sites.honk:250-260`), with the CPU export contract
   open in `docs/findings/lower-cpu-export-contract.md`. Until it lands a
   kernel is built by the `build` command, not by `lower(kernel)` from a
   Honk build program.
3. **Sections, symbols, alignment.** Native objects have fixed `.text`,
   `.data` and `.tbss` sections aligned to at least 16
   (`honkc/be/x64/emit_obj.honk:40-70`) and internal names
   `s{spec}_{qname}` (`honkc/be/lower/lower.honk:243`); exports with C
   names exist only in the C backend. A loader header (Multiboot, PVH note)
   and page-aligned tables therefore go in the assembly shim or in frames
   the kernel maps (`docs/findings/address-to-reference.md`). UEFI (Q2)
   loads PE32+ images, and honkc writes only ELF objects
   (`honkc/be/obj/elf.honk`): the shim's build links them and converts the
   result, as gnu-efi does with `objcopy`, which needs code a loader can
   relocate. Whether honkc's x64 objects are such code is unchecked. The C
   path can instead drive `cl` or `clang-cl` (`honkc/driver/stage_tool.honk:136-150`),
   which write COFF objects; whether that route links a UEFI image is
   unchecked too.

## Runtime services

4. **M1. The runtime is hosted C.** Lowered code calls `gs_*` symbols for
   memory (`gs_ir_memcpy`, `gs_ir_memset`, `gs_ir_memeq`), data stacks
   (`gs_ir_dstack`), check failures (`gs_idxfail`, `gs_ovf`, `gs_divfail`,
   `gs_checkfail`, `gs_abort`), stack checks, catch frames and `defer`,
   formatting, threads, queues and atomics (string literals in
   `honkc/be/lower/` and `honkc/be/lower/host.honk`). Their implementation,
   honk0's C runtime embedded by `honkc/cg/runtime.honk`, uses stdio,
   `setjmp`, `mmap`, signals, `execinfo`, pthreads and `dlfcn`
   (`crates/honk0/src/runtime/impl_core.rs`, `impl_io.rs`, `native.rs`,
   `threads.rs`, `os_core.rs`).
   A kernel needs these symbols over its own console, memory and halt.
   `docs/findings/freestanding-target.md`.
5. **M1. Data stacks assume an OS.** They are `mmap(MAP_NORESERVE)`
   reservations with `mprotect` guard gaps
   (`honkc/driver/stage_x64.honk:116-130`), overflow caught by the
   `SIGSEGV` handler. The kernel must reserve them in its own page tables,
   once per VM mm for the code handling that VM's exits
   (DESIGN.md §1). `docs/findings/freestanding-target.md`.
6. **M1. Stack overflow relies on a signal.** `honkc/be/x64/stkguard.honk`
   omits stack checks in a module with no catch region, thread or
   `stack(n)` and lets the guard fault report through `gs_fault_handler`
   (`crates/honk0/src/runtime/impl_core.rs:583-633`). In a kernel that
   fault is a page fault to take on a separate stack (an IST entry).
   Under Q7 a proven depth bound removes every kernel `Check::stack`
   (DESIGN.md §1, which also says how every kernel function is `proven`),
   so native-stack overflow is a kernel bug, the guard page
   its trap; data-stack exhaustion is not covered
   (`docs/findings/data-stack-exhaustion-evidence.md`).
   `docs/findings/freestanding-target.md` (`Check::stack`).
7. **M1. Thread-local storage.** `return … from` channels are `.tbss` data
   reached through `fs:` (`honkc/be/lower/nlr.honk:30-40`), so the kernel
   must lay out TLS and set each CPU's FS base before running Honk code.
8. **Abort path.** A failed check longjmps to the nearest catch frame or
   writes to stderr and exits 70
   (`gs_fail`, `crates/honk0/src/runtime/impl_core.rs:112-140`). With
   every kernel function `proven` and every entry `abortfree` (Q7,
   DESIGN.md §1), Honk code in the kernel never reaches it, but the link
   still needs the symbols.
9. **Threads and queues** are pthreads and `malloc`ed queues
   (`crates/honk0/src/runtime/threads.rs:225-261`, `:357-380`); atomics
   exist only as sequentially consistent `atomic` globals, lowered to calls
   into the glue (`honkc/be/lower/extn.honk:149-170`). Needed from
   milestone 6. Q6, `docs/findings/handler-storage-between-threads.md`.

## Hardware access

10. **M1. No privileged instructions.** The IR has no system, fence, atomic
    or volatile operation (`honkc/demand/be_ir.honk:33-83`) and the x86-64
    encoder no `in`/`out`, `rdmsr`/`wrmsr`, control-register moves,
    `lgdt`/`lidt`, `cli`/`sti`/`hlt`, `invlpg`, `cpuid` or virtualization
    instruction (`honkc/be/x64/x64_enc.honk`). The C backend calls any
    `extern fn` (so assembly stubs work there), but native x64 accepts only
    the runtime externs `honkc/be/lower` knows (not `gs_ffi_*`, gap 12),
    `extern "lib"` ones bound from a dynamic library, and one naming the
    program's own export (`honkc/be/lower/call.honk:331-353`), none of which
    reaches a stub linked into a freestanding image. Serial output needs
    `out`. `docs/findings/privileged-instructions.md`.
11. **M1. No interrupt entry.** The x86-64 ABI is SysV only
    (`honkc/be/x64/x64_abi.honk`), with no interrupt or naked convention.
    Native code appears not to use the red zone (`SYSV_RED_ZONE` is
    unreferenced) but the C path compiled by `cc` does without
    `-mno-red-zone`; floats use XMM registers and the `vector` pass, always
    on for x86-64, emits SSE for integer loops (`honkc/be/README.md:166-170`),
    so trampolines save that state or kernel code avoids it. UEFI's
    services use the Microsoft x64 convention, so only the shim calls them
    (Q2). `docs/findings/hardware-entry-points.md`.
12. **Memory at a given address is reached through exports.**
    `stdlib/ffi.honk` copies bytes out from a `u64` address through its own
    `gs_ffi_*` externs, which native x64 rejects (gap 10). References have
    no casts (`docs/design/language/03.8-references.md`), but a foreign
    caller may pass an `export fn` a `T&` or `T[:]` parameter
    (`docs/design/language/07.11-c-exports.md`), so the boot shim can hand
    Honk memory at a fixed address to read and write in place. That works
    on the C path; native x64 has no C-named exports (gap 3), and §7.11's
    "Honk storage reachable through references" leaves open whether MMIO
    or page tables may be passed. There is no volatile access, and ordering
    exists only through `atomic` globals (language §11.1). Page tables,
    MMIO, the memory map and guest memory need all of these (milestone 2).
    `docs/findings/address-to-reference.md`.

## State across kernel images

13. **State between kernel entries.** The kernel is entered afresh on each
    exit and interrupt, and handler storage lasts for its `with` region
    (`docs/design/03.7-capability-instances.md`). Its records live either
    in a `with` region an entry reaches
    (`docs/findings/hardware-entry-points.md`) or in memory the boot shim
    passes to exports (gap 12). Across a handover no image reads another's
    records: state moves as a program (HANDOVER.md, Q5), and hardware
    tables are reached in place by physical address (gap 12). Milestone 2.
14. **Handover machinery** is implementation work: a WebAssembly
    interpreter and module emitter in Honk, a hook set per image, and two
    images mapped and running at once. Milestone 4.

## Base guest and self-hosting

15. **The hypervisor side of a Linux guest** is all unbuilt: a boot path
    (`boot_params` and an MP table), CPUID and MSR policy, a virtual
    interrupt controller and clock, a serial console, and, if its devices
    are virtio (Q8), back ends in service VMs (DESIGN.md §1). Milestone 5. Q8,
    [BASE-GUEST.md](BASE-GUEST.md).
16. **A Honk library OS** as the base guest needs gaps 1-12 again at guest
    privilege, plus the system calls glibc, cargo, rustc, `cc` and honkc
    use (BASE-GUEST.md). Q8.
17. **Testing a kernel from inside** needs nested virtualization exposed to
    the guest, QEMU's TCG run within it, or a handover with rollback. Q9.

## Present and usable

* Packed layouts (`docs/design/language/13-c-representation.md` §13.2)
  match hardware records such as descriptors, page-table entries and the
  SVM control block, given 4 KiB-aligned placement (gap 12).
* `to_bytes`/`from_bytes` over self-relative references
  (`honkc/be/lower/fb.honk`, `honkc/cg/cg_builtins_threads_bytes2.honk`),
  and pool-relative references themselves, are implemented in honkc.
* `verified(abortfree)` is judged by honkc (`honkc/tc/tc_calls_extern.honk`,
  `honkc/tc/tc_calls_funval.honk`).
* The ELF writer (`honkc/be/obj/elf.honk`) and a64's static link show the
  shape of a freestanding link.
