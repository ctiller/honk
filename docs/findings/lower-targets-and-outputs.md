# The `Target` type and what each target's bytes are

`docs/design/05.3-compiled-code-and-lower.md` writes `Target.SpirV`;
`docs/findings/lower-program-bindings.md` records the owner's targets
HostC, X86, Aarch64 and SpirV. No section declares `Target` or says what
`lower` returns for each.

Points to settle:

* Where `Target` is declared (prelude, `std`, a `lower` module) and whether
  it is closed (an `enum`) or open (a backend registers a target).
* HostC: C99 source text, or compiled code through the host's C compiler or
  `libtcc` (§5.3)?
* X86 and Aarch64: a relocatable object, a linked executable, or raw code;
  for which operating system and object format (ELF, Mach-O, COFF), ABI
  (SysV, AAPCS64), and CPU features; and whether the C runtime
  (`crates/honk0/src/runtime`) is linked in or left to the caller.
* SpirV: the SPIR-V version, the execution model (GLCompute only?), the
  capabilities and the addressing and memory models a module may declare.
* Whether a target's stack budgets (`docs/design/05-reference-semantics.md`
  §5.1) are part of `Target` or fixed per target.

Related: `docs/findings/lower-wgsl-target.md`.
