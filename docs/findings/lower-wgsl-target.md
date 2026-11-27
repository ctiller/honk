# WGSL as a `lower` target

The owner asked (2026-11-27) whether WGSL should be a target beside
SpirV. `docs/design/05.3-compiled-code-and-lower.md` names only `Target.SpirV`
among GPU targets, and `docs/findings/lower-program-bindings.md` records
HostC, X86, Aarch64 and SpirV.

WGSL is text, with its own limits: no 64-bit integers or floats in core
WGSL, no pointers in storage beyond its address spaces, structured control
flow only, and no recursion.

Options (none picked):

* (a) `Target.Wgsl` with its own subset, written by its own backend;
* (b) `Target.Wgsl` defined as the SpirV subset further limited to what WGSL
  can say (32-bit scalars only), so a program that lowers to one lowers to
  the other;
* (c) no WGSL target; WGSL comes from SPIR-V through an outside translator.

For (a) or (b): which 64-bit Honk types are rejected and where, and how its
output is tested (`docs/findings/lower-testing.md`).
