# How `lower`'s output is tested

`docs/rules/testing.md` tests a program by its outcome under `honki` and
the compilers. Nothing says how a test checks `lower(p, target)`'s bytes
against `honki` (`docs/design/05.3-compiled-code-and-lower.md` owes that
correspondence).

Points to settle:

* The case form: a frontmatter key naming the targets a case also runs on,
  or cases of their own under `tests/`.
* How a SpirV or WGSL case runs: on a Vulkan or WebGPU device (a software
  one such as a CPU driver is enough), with what dispatch size, and how its
  results come back to compare with `honki`'s stdout and outcome.
* For X86 and Aarch64 outside the host: on an emulator or a simulator, and
  whether a case may be skipped where neither exists.
* What `lower`'s own rejections (a backend `requires`, an unsupported
  construct) look like in a reject case: the message and position.
