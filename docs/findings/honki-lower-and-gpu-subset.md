# `honki` and `tests/` lag `lower(p)` static checking and GPU subset rules

Targets §5.3 (`docs/design/05.3-compiled-code-and-lower.md`), §5.5
(`docs/design/05.5-runs-threads-and-the-tape.md`), and §5.6
(`docs/design/05.6-targets-and-shaders.md`) specify `std.lower`
(`std::lower::Lower`, `HostC`, `X86`, `Aarch64`, `SpirV`, `Wgsl`, and `*With`
option variants), `std.gpu` capabilities, stage types, and handlers,
`lower(p<...>)` static row-binding and target-subset rules (checked by the
reference checker at `phase: "typecheck"` with primary position inside `p`), GPU
float-envelope tape choices in `honki`, and `tests/lower/` differential and
rejection cases.

`honki/check/` and `honki/run/` do not yet check `lower(p<...>)`, `std.lower` /
`std.gpu`, or GPU float-envelope tape choices, and `tests/lower/` has not yet
been populated.
