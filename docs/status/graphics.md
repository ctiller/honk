# Vulkan graphics prototype

The Windows x64 offscreen runtime uses Honk shaders with injected
`graphics::Graphics`, `vkdriver::Driver` and `native_memory::Memory` effects.
It calls Vulkan and Windows APIs directly with existing honkc syntax
and runtime dependencies.

Current limits: RGBA8 UNORM, triangle lists, extents 1..4096 per axis, and
compiler-produced compatible shaders. Both stages can read the same
`Draw.push_constants` block. Supply `bytes_of` a live one-element array
of the uniform type. Sizes must be multiples of four up to 128 bytes.
Both stages can also read one `Draw.storage` descriptor in set 0.
`Storage.Read` takes a binding number and the bytes of whole elements,
with a nonzero size divisible by four and at most 128 MiB.
Matching shader layouts are the caller's responsibility. Geometry can use
generated vertices or one interleaved vertex stream with bounded draw ranges,
optionally indexed with little-endian u16/u32 values and a signed base vertex.
Streams support scalar and vector f32/u32/i32 attributes and RGBA8 UNORM.
Draws support normalized clear colors, framebuffer-intersected pixel clips,
and replacement, straight-alpha or premultiplied-alpha source-over blending.
Buffers and pipelines are recreated per draw. A Vulkan session keeps its
instance, device and queue after a successful readback. Optional
`vulkan::prepare` returns the adapter name and vendor ID before drawing.
Adapter or validation changes and missing index features restart the device.
Retries clean up failed frames. Hardware image
samplers, windowing, presentation, Linux bindings, DX12 and WebGPU
are unimplemented.
Devices must support `VK_KHR_shader_float_controls` with f32 signed-zero,
infinity and NaN preservation and round-to-nearest-even.
Nonempty u32 indexed draws also require `fullDrawIndexUint32`.

Demands are in `stdlib/std/graphics/demand.honk`,
`stdlib/std/graphics/geometry_demand.honk`,
`stdlib/std/graphics/vulkan/demand.honk`,
`stdlib/std/graphics/vulkan/driver_demand.honk`, `stdlib/std/os/memory/demand.honk`
and `honkc/demand/be_shader.honk`. Output-size, successful-close and draw-range
postconditions have runtime checks. Foreign-memory obligations are trusted;
device-loss and indeterminate-wait paths have not been induced on hardware.

Run with native Windows honkc from the repository root.

```
python honkc/be/shader/graphics_check.py --honkc build/honkc.exe
```

An earlier matrix stopped at `driver_failure -O0` with exit `0xC0000005`;
its generated C, executable and object were retained. Native failures were also
observed in indexed-render and baseline vertex-stream checks. Exact-binary
replays have passed. A later run passed all 45 pre-uniform cases at
`-O0`, `-O1` and `-O2`. The earlier intermittent failure remains unexplained.
Both devices passed the push constant test through the last word of a
128-byte block at all three levels. Host-allocation sweeps use device 0.
Both 8x8 and 16x4 images matched CPU execution exactly on Intel Iris Xe and
NVIDIA RTX 4090 Laptop. Host-allocation sweeps cleaned up all 33 generated-draw
and 35 vertex-stream failure points, plus 36 for u32 indexed draws; failed draws
preserved output. Injected driver failures covered all 18 generated-draw,
22 vertex-stream and 26 u16 indexed-draw creation, allocation, binding and
mapping calls on each GPU. Failed outputs
were not released as handles; successful allocations were released once.
The read-only buffer sweep also passed at `-O0` on both devices, covering
25 driver failure points including descriptor creation and allocation.
Session tests at all three optimization levels check device creation counts,
adapter and feature changes, cleanup after a failed upload and recovery
after injected indeterminate queue and device waits.
`cargo test --workspace` and Clippy passed.
Clip intersection and invalid-clear rejection passed. Both devices matched
overlapping alpha blends and pre-blend source clamping; RGBA8 blend checks
allow one byte of rounding variation.
Both devices passed all thirteen vertex formats, component defaults, packed
attributes, nonzero first vertices, clipping and empty draw ranges.
Indexed GUI meshes passed with both index widths, signed base offsets and
interpolated UVs. Simulated absence of `fullDrawIndexUint32` returned `NoDevice`
without leaks.

The complete example is `honkc/be/shader/testdata/graphics/render.honk`.

## Godot 4.7.2 canvas

The [offscreen port](../../ports/godot/README.md) supports Node2D transforms,
relative node paths, reparenting, visibility, modulation, Y and Z sorting,
pixel snapping, solid geometry and Sprite2D frames and regions.
CanvasLayer controls stacking, visibility, transforms and viewport following.
Each canvas supports one visible CanvasModulate after texture sampling.

Static Polygon2D supports concavity, indexed faces, internal vertices,
inversion, vertex colors and transformed UVs. No skeletal deformation
or runtime mesh edits.

Static Line2D supports open and closed strips, sharp, bevel and round
joins, box and round caps, tiled or stretched textures and width
curves baked at 1–1000 samples. Curves accept `_data` and `point_N/`
fields. Explicit `point_count` stops at 65,536.
Gradients interpolate in sRGB, linear sRGB and Oklab with linear,
constant or cubic modes. GradientTexture1D and GradientTexture2D support
RGBA8 and HDR up to 8,388,608 texels. 2D fills include linear, radial,
square and conic with clamp, repeat or mirror.

Camera2D supports both anchors, signed zoom, offset, rotation, limits and
snapping. Use `make_current` to switch and `set_camera` to edit. Disabling
or detaching the active camera selects the first enabled one in tree
order or restores identity. `current_view` returns the unsnapped view and center.

For one initially current camera, `advance_camera` supports drag margins,
offsets and smoothing of position, rotation and limits. Supply the viewport
size and fixed delta before each draw. Edit one setting per tick, passing
`zoom_write` for repeated zoom assignments. Automatic scheduling, switching
during smoothing, physics interpolation and custom viewports are unsupported.

Parallax2D supports tracking, limits, autoscroll and nested repeats.
Use `begin_scroll` and `finish_scroll` for fixed ticks under a scrolling
ancestor. Extra geometry is limited to 128 MiB per frame.

Camera, layer, parallax, polygon, line, gradient, texture, curve,
resource loading and sampling code, including the shaders, is
idiomatic Honk that matches Honk's specs. Loading uses `TransformMath`
for trig and square roots, `ColorMath` for powers and cube roots and
`ResourceNumbers` for decimal names. Host handlers use `Foreign`.
Standard `math` lacks §12.2's Math capability.

AnimatedSprite2D plays named SpriteFrames clips with relative durations,
null frames and one-shot, linear or ping-pong playback.
Set `sprite_frames` before animation, autoplay and frame.
Autoplay starts on instantiation. Nonnegative deltas advance ordered frame,
animation, loop and finish signals. No library edits or reentrant callbacks.

Sprites share PNGs, gradient textures and nested AtlasTexture views.
Nonnegative regions and margins clip at each level after flips.
UV clipping covers Sprite2D regions and AtlasTexture's `filter_clip`.
Items inherit filtering (linear or nearest) and addressing (clamp,
repeat or mirror) independently. Defaults are linear and clamp.

One indexed batch per frame. Both Honk shader stages read a shared
76-byte block through `gpu::Uniform`. Layer transforms, modulation
and shared texture pixels use `gpu::ReadStorage<f32[4]>` at set 0, binding 3.

`tscn::Resources` loads format-3 scenes, external PackedScenes and PNGs.
Gradient, Curve, GradientTexture1D/2D, AtlasTexture and SpriteFrames
can be embedded or shared as format-3 `.tres`. Tested `resource_name`
values include strings, StringName, numbers, booleans and null.
`Fs` reads normalized project and relative paths. Non-interlaced
8-bit PNGs support grayscale, RGB, indexed, grayscale-alpha and RGBA,
all five filters and transparency. RGBA8 uses default alpha edge repair.
Gamma values other than 45455, escaped node names, scripts, other resources,
binary formats, custom imports, general node lifecycle, mipmaps, text
and 3D are unsupported.

The [fingerprinter](../../ports/godot/fingerprint.py) pairs GPUs by name
with Godot's mobile renderer and native loader. It compares four world
points (local for CanvasLayer) and exact 32×32 RGBA8 frames. 135 playback
records cover clip, frame, progress, speed, playing flag and signals at
125 ms ticks and between edits. 5,058 camera records track selection,
canvas transform, center and four screen points after scrolling,
including 325 layer, 360 polygon, 840 gradient texture and 1,380
line frames (420 gradients, 540 curves). 120 frames cover 108 resource
name queries. 679 motion samples at 125 ms include target and rotation.
894 frames add 1,964 parallax records of positions, offsets, repeats
and processing state. Camera edits use initial depth-first order. See
[run instructions](../../ports/godot/README.md#checks).

All 5504 frames from 837 scenes matched Godot 4.7.2 (ed1daf0bf) at `-O0`,
`-O1` and `-O2`. Vertex snapping approximates fused mobile operations
with compensated binary32 dot products. Rounding order and extreme
scales can change coverage near half pixels.

48 nearest grids compare 49,152 samples across clamp, repeat and mirror.
Ten linear grids check 10,240 samples on mirrored tiles and tinted ramps.
`canvas::filter_precision(session.vendor_id)` selects the empirical profile.
RTX rounds UVs down to 21 fractional bits, or 22 if either dimension exceeds
8192. Iris Xe (the default) truncates toward zero to 22. Both use eight fractional
bits per linear weight. RTX also rounds their product to eight bits
and the filtered RGBA8 sample to 16 bits per channel before tinting.
HDR filtering uses a shared exponent and compensated sums. Other devices,
UV boundaries and rounding ties can differ.

| Adapter | Frame stream SHA-256 |
| --- | --- |
| Intel Iris Xe | `dab68d0ce1947668f58676a272cafa0d7af2a7c6bc434cbd802584f9e89190a3` |
| NVIDIA RTX 4090 Laptop | `55e32f0eca6d900f94edc3486399816cc337f96c9b7c664d0acbb8a23d7646e6` |
