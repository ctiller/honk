# How do privileged instructions enter Honk code?

A kernel needs `rdmsr`/`wrmsr`, control-register moves, `lgdt`/`lidt`,
port I/O, `cli`/`sti`/`hlt`, `invlpg`, `cpuid` and virtualization
instructions. The language has no way to emit an instruction it does not
already use.

* **Assembly stubs through `extern fn`**, each with the trusted empty row
  `/ {}` (`docs/design/language/07.10-extern-fn.md`,
  `docs/design/03.5-platform-effects.md`): no language change, but every
  operation is a C-ABI call no optimizer sees through, and each stub is a
  trusted assumption.
* **Built-in intrinsics** in a standard module, lowered by the `X86` and
  `Aarch64` targets to single instructions with known clobbers; `honki`
  needs a meaning for each.
* **Inline assembly**, with operands and clobbers.

Which route, and does each intrinsic perform a capability (so `honki` and
tests can supply a model of the hardware) or is it a plain builtin?
