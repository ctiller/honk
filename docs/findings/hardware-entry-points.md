# Are interrupts, exceptions and VM exits entry points?

`docs/design/03.6-entry-points.md` lists the entry points: `program main`,
workers, and `export fn`. A kernel is also entered by hardware:
exceptions, interrupts, and in a hypervisor VM exits, each with a stack
and register frame the hardware defines, interrupts at any instruction.

1. Is a handler for these an `export fn` reached from an assembly
   trampoline, or a new entry-point kind the compiler lowers with its own
   convention?
2. Which capabilities and defaults does it have (effects §3.6 installs
   defaults per entry point)? Can it reach handlers the interrupted code
   installed, or only state of its own?
3. Interrupted code may hold borrows of state the entry also uses. Is
   masking interrupts around such code visible to the checker (say, a
   capability whose handler masks them), or a convention outside the
   language?
