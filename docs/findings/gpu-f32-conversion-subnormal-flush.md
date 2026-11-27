# `05.5` omits `SpirV`/`Wgsl` subnormal flushes on `f64 as f32`, `f32 as f64`, and `f32 as Int`

Targets §5.5 (`docs/design/05.5-runs-threads-and-the-tape.md`) and §5.6
(`docs/design/05.6-targets-and-shaders.md`) model `SpirV`/`Wgsl` `f32`
subnormal flushing on the tape so every compiled GPU execution corresponds to a
`honki` tape (`docs/design/05.3-compiled-code-and-lower.md`). Three `f32`
conversion forms disagree with that correspondence:

* Language §6.3 (`docs/design/language/06.3-conversions.md`) and
  `tests/runtime/float_conversions_unchecked.honk` define `x as f32` and
  `x as! f32` identically (`1e-40 as f32` and `1e-40 as! f32` both produce
  subnormal `f32` bits `0x000116c2` in `honki` and `honk0`), yet §5.5 lists
  only `f64 as! f32` (bit 4), leaving `f64 as f32` under `SpirVWith`
  (`float64: true`) at `0` tape words while SPIR-V `OpFConvert` may flush its
  subnormal `f32` output to `+0.0`.
* §5.5 assigns `0` tape words to `f32 as f64` and integer/float conversions.
  However, for `sub = binary::f32_of_bits(1)` (`1.4e-45f32`), `sub as i32`
  performs `Check::convert` in `honki` and `honk0` (catchable via `with Check`
  in an `abortfree` GPU shader), whereas flushing `sub` to `+0.0f32` on GPU
  yields `0` without `Check::convert`; under `SpirVWith` (`float64: true`),
  Vulkan also permits `OpFConvert` (`f32 -> f64`) to flush subnormal `f32`
  inputs to `±0.0f64`.

Fix: include `f64 as f32` with `f64 as! f32` (bit 4), and either draw bit 1
(input `f32` flush) on `SpirV`/`Wgsl` `f32 -> f64` and checked `f32 as Int`
conversions in §5.5 or require GPU backends to lower those conversions via
integer bit extraction without subnormal flushing.
