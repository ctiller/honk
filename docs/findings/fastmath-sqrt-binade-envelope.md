# `std::gpu::FastMath` `sqrt` `±3`-rank envelope is narrower than Vulkan/WGSL `sqrt`

Targets §5.6 (`docs/design/05.6-targets-and-shaders.md`) specifies that
`std::gpu::FastMath` lowers `f32` `sqrt` to native SFU operations on `SpirV`
and `Wgsl` under §5.5's `FastMath` envelope, and §5.5
(`docs/design/05.5-runs-threads-and-the-tape.md`) bounds `sqrt` (`k != 0`) to
`±3` ranks around `[rd(y*), ru(y*)]` clamped to `[-0.0, +inf]`.

Both Vulkan's SPIR-V environment (`GLSL.std.450 Sqrt`) and WGSL (`sqrt`) define
`f32` `sqrt(x)` accuracy as inherited from `1.0 / inverseSqrt(x)`, where
`inverseSqrt` has a `2` ULP bound and `1.0 / y` has a `2.5` ULP bound. Just
below any even-exponent binade boundary `2^(2m)` (`x = 0x3f7fffff` =
`1 - 2^-24`), `1 / sqrt(x)` lies in `[1.0, 2.0)` where `1` ULP (`2^-23`) is
twice the output ULP (`2^-24`) below `1.0`: a conforming `inverseSqrt(x)` =
`0x3f800002` (`1.75 <= 2` ULP) followed by a conforming `1.0 / 0x3f800002` =
`0x3f7ffffa` (`2.0 <= 2.5` ULP) yields `0x3f7ffffa`, which is `5` ranks below
`rd(sqrt(x)) = 0x3f7fffff` (and up to `2 * 2 + 2.5 = 6.5`, i.e. `7` ranks, in
the worst case), outside §5.5's `[0x3f7ffffc, 0x3f800003]`.

Fix: widen `FastMath` `sqrt`'s `k != 0` envelope in
`docs/design/05.5-runs-threads-and-the-tape.md` from `±3` ranks to `±7` ranks
around `[rd(y*), ru(y*)]` clamped to `[-0.0, +inf]`.
