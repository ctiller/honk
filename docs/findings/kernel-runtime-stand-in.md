# Stand-in: a kernel-supplied runtime for a program with no OS

Open: `docs/findings/freestanding-target.md`. The hypervisor slice
(`os/hv/build.sh`) needed an answer to build, and took this one for
Craig's audit; nothing in the language or compilers changed.

* Target: `X86` plus a runtime the program supplies (its Q1, third
  option). honkc already emits a program unit against an external runtime
  (`GS_SEPARATE_RUNTIME`, `honkc/cg/cg_assemble.honk`), so os/hv/krt/
  implemented just the `gs_*` symbols that unit links to. Why: no compiler
  change, and the symbols the program needs are the contract. Cost: that
  contract (runtime.h's `GS_API` list) is honkc's internal interface, not
  specified anywhere.
* Data stacks (Q2): fixed, committed 4 MiB regions cut from one pool at
  start, with no guard gap and no checked bounds, so overflow goes
  undetected, a hole beside `docs/findings/data-stack-exhaustion-evidence.md`.
* Defaults (Q3): an unhandled `Check` or `Abort` reports on the serial
  port and stops the machine, as would `Check::stack` within 64 KiB of
  the shim's 1 MiB native stack's end; but honkc checks only calls into a
  recursive cycle, the slice has none, and a deep chain overruns that
  stack unseen, like the data stacks. There is no `Os` or
  `Thread`. `Foreign` is performed only by the shim's externs.
* Registers (Q4): everything is built `-mno-red-zone -mgeneral-regs-only`,
  so guest vector state survives exits unsaved.

Should the spec name this target and its runtime contract, or should
honkc gain a freestanding mode that emits the runtime itself?

Craig, 2026-12-14: honkc gains a freestanding mode on `X86` that emits
the runtime itself, so the `gs_*` list stays internal; os/hv/krt/ goes.

Superseded: the slice builds with `--freestanding`
(`docs/findings/freestanding-mode.md`); os/hv/krt/ was removed.
