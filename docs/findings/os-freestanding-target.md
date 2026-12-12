# What does a lowering target without a host OS supply?

`docs/design/05.6-targets-and-shaders.md` says CPU targets supply the
`Check`, `Abort`, `Os`, `Foreign` and `Thread` defaults and emit
`gs_*`/`hk_*` externals on demand; language §10.4
(`docs/design/language/10-compilation-model.md`) and §13.4
(`docs/design/language/13-c-representation.md`) have the runtime reserve
data stacks as address-space regions with guard gaps, committed on demand.
On bare metal no OS provides these (details in `os/GAPS.md`).

Questions:

1. Is a freestanding kernel a new target handler (beside `X86`), an option
   of `CpuOpts`, or `X86` plus a runtime the kernel itself provides for the
   `gs_*`/`hk_*` symbols (then that symbol set becomes a contract)?
2. Data stacks: does the kernel reserve and map them itself (it owns the
   page tables, so it can place guard gaps, but committing on demand needs
   its own page-fault handler), are they fixed and fully committed at boot,
   or does the target use §10.4's index-based references and checked bounds?
3. What are the unhandled `Abort` default and `Check::stack` on bare metal
   (see also `os-abort-policy`), and which of `Os`, `Thread`, `Foreign` exist?
