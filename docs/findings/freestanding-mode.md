# `build --freestanding`: honkc's runtime for a program with no OS

Craig's answer in `docs/findings/kernel-runtime-stand-in.md` gave X86 a
freestanding mode, built for audit: `docs/design/05.6-targets-and-shaders.md`
and `docs/design/07.1-commands.md` lack it.

* `honkc build --freestanding --header h.h x.honk -o x.c` builds a library
  as `--lib` does (language §7.11), C only, for the kernel's toolchain:
  one unit holds the program and its runtime (`honkc/cg/freestanding_rt.h`).
  It defines `memcpy`, `memmove`, `memset` and `memcmp` weakly, and
  exports `gs_fs_failure` and three `gs_fs_` assembly routines, nothing
  else; an extern or export may not take the C names it defines.
* Memory: one static pool (`GS_FS_POOL`, 64 MiB). The heap grows up from
  its start, and data-stack regions come down from its end, committed
  whole (`docs/findings/data-stack-capacity-check.md`).
* Native stack: each export call takes a limit `GS_FS_HOST_STACK` below
  it. No guard page: entries and calls into a recursive cycle check room
  for the callee's frame (all locals its C declares) plus its deepest
  call chain outside a cycle; a cycle's function checks again once in;
  a handler or defer, run where a failure was, may move to an unwind
  stack. When `Check::stack` comes depends on the C compiler.
* A failure an entry does not handle never unwinds into foreign frames. It
  keeps its message in `gs_fs_failure` and stops the processor
  (`cli; hlt`). An entry puts every data stack's top back as it returns,
  so what a caught failure left pushed is given back then: honkc restores
  no watermark on an unwind, which §9.3 asks for
  (`docs/design/language/09.3-runtime-checks.md`).
* Not linked: `Os`, `Thread`, `print`, float text, exact arithmetic,
  queues, slice pools, atomics the C compiler leaves to libatomic.
* Code must be built without red zone or SSE (as `os/hv/build.sh`
  does); honkc does not check.

Is this the target's shape, and which of its numbers (pool, stacks)
should be language options rather than C macros?
