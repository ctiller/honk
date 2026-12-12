# What does a lowering target without a host OS supply?

`docs/design/05.6-targets-and-shaders.md` has CPU targets supply the
`Check`, `Abort`, `Os`, `Foreign` and `Thread` defaults and emit
`gs_*`/`hk_*` externals on demand; language §10.4
(`docs/design/language/10-compilation-model.md`) and §13.4
(`docs/design/language/13-c-representation.md`) have the runtime reserve
data stacks as address-space regions with guard gaps, committed on demand.
A program that is itself the operating system (a kernel or hypervisor) has
no OS to provide these, and the spec names no target for it.

1. Is such a program a new target handler beside `X86`, a `CpuOpts`
   option, or `X86` plus a runtime the program supplies for the
   `gs_*`/`hk_*` symbols (which then become a contract)?
2. Data stacks: does the program reserve and map them in its own page
   tables (committing on demand needs its own page-fault handling), are
   they fixed and committed at start, or does the target use §10.4's
   index-based references and checked bounds?
3. What are the unhandled `Abort` default and `Check::stack` there; which
   of `Os`, `Thread` and `Foreign` exist; and what does `thread_spawn`
   start (a processor)?
4. Must code for this target avoid the red zone and SSE registers, so
   interrupt entries need not save them (`docs/findings/hardware-entry-points.md`)?
