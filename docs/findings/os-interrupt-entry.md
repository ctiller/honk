# Are interrupts, exceptions and VM exits a kind of entry point?

`docs/design/03.6-entry-points.md` lists the entry points: `program main`,
workers, and `export fn`. A kernel is also entered by hardware: exceptions,
interrupts, and (in `os/DESIGN.md` §1) VM exits, each on a stack and with a
register frame the hardware defines, at any instruction for interrupts.

Questions:

1. Is a handler for these an `export fn` reached from an assembly trampoline
   (saving registers, `iretq` after), or a new entry-point kind the compiler
   lowers with its own convention?
2. Which capabilities and defaults does such an entry have (effects §3.6
   installs defaults per entry point)? Can it reach the state handlers the
   interrupted code installed, or only a separate per-CPU state?
3. Interrupted code may hold borrows of kernel state. Must kernel code that
   touches shared state run with interrupts disabled, and is that visible
   to the checker (a capability whose handler masks interrupts), or a
   convention outside the language?
4. Kernel code may not use the red zone or SSE registers unless entries
   save them; is that a target option or a fixed rule of the kernel target
   (`os-freestanding-target`)?
