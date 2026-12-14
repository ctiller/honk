# `build --freestanding`: honkc's runtime for a program with no OS

Craig's answer in `docs/findings/kernel-runtime-stand-in.md` gave X86 a
freestanding mode. Built for audit; `docs/design/05.6-targets-and-shaders.md`
and `docs/design/07.1-commands.md` have no text for it yet.

* `honkc build --freestanding --header h.h x.honk -o x.c` builds a library
  as `--lib` does (language §7.11), C only: one unit holds the program
  and its runtime (`honkc/cg/freestanding_rt.h`). Why C only: the
  kernel's own toolchain compiles it. The unit defines `memcpy`,
  `memmove`, `memset` and `memcmp` weakly, and exports `gs_fs_failure` and
  three `gs_fs_` assembly routines. Nothing else is exported, and an
  extern or export may not take the C library names it defines.
* Memory: one static pool (`GS_FS_POOL`, 64 MiB). The heap grows up from
  its start, and data-stack regions come down from its end, committed
  whole (`docs/findings/data-stack-capacity-check.md`).
* Native stack: each export call takes a limit `GS_FS_HOST_STACK` below
  it. No guard page: a call into a recursive cycle checks room for the
  callee's frame (the sum of every local its C declares); the callee and
  a nested export check again once it is allocated, failing on an
  emergency stack. Deep non-recursive chains overrun unseen. Should every
  frame check?
* A failure an entry does not handle never unwinds into foreign frames. It
  keeps its message in `gs_fs_failure` and stops the processor
  (`cli; hlt`). An entry puts every data stack's top back as it returns,
  so what a caught failure left pushed is given back then: honkc restores
  no watermark on an unwind, which §9.3 asks for
  (`docs/design/language/09.3-runtime-checks.md`).
* Not linked: `Os`, `Thread`, `print`, float text, exact arithmetic, and
  queues.
* Code must be compiled without the red zone or SSE (the slice's
  `os/hv/build.sh`); honkc does not enforce it.

Is this the target's shape, and which of its numbers (pool, stacks) should
be options of the language rather than C macros?
