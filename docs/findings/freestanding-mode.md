# `build --freestanding`: honkc's runtime for a program with no OS

Craig's answer in `docs/findings/kernel-runtime-stand-in.md` gave X86 a
freestanding mode. Built for audit; `docs/design/05.6-targets-and-shaders.md`
and `docs/design/07.1-commands.md` have no text for it yet.

* `honkc build --freestanding --header h.h x.honk -o x.c` builds a library
  as `--lib` does (language §7.11), C only: the unit holds the program
  and its runtime (`honkc/cg/freestanding_rt.h`), and `gs_*` names stay
  internal. Why C only: the kernel's own toolchain compiles it.
* Memory: one static pool (`GS_FS_POOL`, 64 MiB) in the unit. The heap
  grows up from its start, and data-stack regions come down from its end,
  committed whole. Growth past a region fails `Check::capacity`
  (`docs/findings/data-stack-capacity-check.md`).
* Native stack: the host's stack. The outermost export call takes a limit
  `GS_FS_HOST_STACK` below it, and `Check::stack` fails there.
* An unhandled `Check` or `Abort` keeps its message in `gs_fs_failure` and
  stops the processor (`cli; hlt`). No `Os`, `Thread` or float formatting
  links. Code must be compiled without the red zone or SSE (the slice's
  `os/hv/build.sh`); honkc does not enforce it.

Is this the target's shape, and which of its numbers (pool, stacks) should
be options of the language rather than C macros?
