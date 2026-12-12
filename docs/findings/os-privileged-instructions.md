# How do privileged instructions enter Honk code?

A kernel needs `rdmsr`/`wrmsr`, control-register moves, `lgdt`/`lidt`,
port I/O, `cli`/`sti`/`hlt`, `invlpg`, `cpuid`, and the virtualization
instructions (`os/GAPS.md`). Honk has no way to emit them today.

* **Assembly stubs called through `extern fn`**, each declared with the
  trusted empty row `/ {}` (`docs/design/language/07.10-extern-fn.md`,
  `docs/design/03.5-platform-effects.md`): works without a language change,
  but every operation is a C-ABI call that no optimizer sees through, and
  each stub is a trusted assumption.
* **Built-in intrinsics** in a standard module (as math externs are planned
  to become builtins), lowered by the `X86`/`Aarch64` backends to single
  instructions with known clobbers; `honki` needs a meaning for each, such
  as a call to a handler.
* **Inline assembly** in the language, with operands and clobbers.

Which route, and, for the second, does each intrinsic perform a capability
(so `honki` and tests can supply a model of it) or is it a plain builtin?
