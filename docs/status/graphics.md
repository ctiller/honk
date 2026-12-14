# Vulkan graphics prototype

The Windows x64 offscreen runtime uses Honk shaders and injected
`graphics::Graphics`, `vkdriver::Driver` and `native_memory::Memory` effects.
It calls the system Vulkan loader and Windows APIs without a C wrapper library
or new foreign function-pointer syntax. Existing honkc runtime dependencies
are unchanged.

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
`vulkan::prepare` exposes the adapter name and Vulkan vendor ID before
the first draw. Changing adapter,
validation mode or requesting a missing index feature starts a new device.
Failed frames go through full cleanup on retry. Hardware image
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

Run from the repository root with native Windows honkc:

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

Static Polygon2D meshes support concave contours, indexed faces, internal
vertices, inversion, vertex colors, transformed UVs and PNG or AtlasTexture
sampling. Skeletal deformation and runtime mesh edits are unsupported.

Static Line2D supports open and closed strips, sharp, bevel and round
joins, box and round caps, and tiled or stretched textures. Local Gradients
support linear, constant and cubic interpolation in sRGB, linear sRGB
and Oklab. Width curves are unsupported.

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

The camera, layer, parallax, polygon, line, gradient and sampling code is
idiomatic Honk that matches Honk's specs. `TransformMath` handles trigonometry
and square roots. `ColorMath` handles powers and cube roots for gradients.
Both host handlers use `Foreign`. Standard `math` still lacks the Math
capability specified in language §12.2.

AnimatedSprite2D supports a local SpriteFrames subresource with named
animations, PNG textures, atlas views or null frames, relative durations and
one-shot, linear or ping-pong playback. Set `sprite_frames` before the
animation, autoplay and frame properties. Instantiation applies autoplay.
Advance players by nonnegative deltas for ordered frame, animation, loop
and finish signals. Library edits and reentrant callbacks are unsupported.

Sprite2D and AnimatedSprite2D can share nested local AtlasTexture views
of a PNG. Regions and margins support nonnegative extents. Source
rectangles are clipped at each level, including after a flip. UV clipping
supports Sprite2D regions and AtlasTexture's `filter_clip`. Items inherit
nearest or linear filtering independently of clamp, repeat and mirror
addressing. The viewport defaults to linear filtering and clamp.

Each frame uses one indexed batch. Honk vertex and fragment programs read
the same 76-byte block through `gpu::Uniform`. Layer transforms, modulation
and shared texture pixels use `gpu::ReadStorage<f32[4]>` at set 0, binding 3.

`tscn::Resources` supplies format-3 text scenes, external PackedScenes and
source PNGs. The disk handler uses `Fs` and resolves project paths and simple
relative paths. The PNG subset covers non-interlaced 8-bit grayscale, RGB,
indexed, grayscale-alpha and RGBA, all five filters and transparency.
The loader applies default transparent-edge color repair to RGBA8 imports.
Gamma values other than 45455, escaped names, scripts, other subresources, binary
resources, custom import settings, the general node lifecycle, mipmaps, text and 3D are
outside this subset.

The [fingerprinter](../../ports/godot/fingerprint.py) pairs Vulkan devices by
name. Its Godot oracle uses the mobile renderer and native scene loader.
It compares four world points (local for CanvasLayer) and every byte of a
32×32 RGBA8 frame. Playback checks include clip, frame, progress, speed,
playing flag and signals at 125 ms ticks and between edits. The 3,558
camera observations cover selection, canvas transform, center and four
screen points after scroll updates, including 325 layer, 360 polygon
and 840 line frames (420 with gradient fixtures).
At 125 ms intervals, 679 motion samples include target and rotation.
894 frames add 1,964 parallax records covering positions, offsets, repeats
and processing state. Camera edits use initial depth-first order. See the
[run instructions](../../ports/godot/README.md#checks).

All 3964 frames from 529 scenes matched Godot 4.7.2 (ed1daf0bf) at `-O0`,
`-O1` and `-O2`. Vertex snapping uses compensated binary32 dot products
to approximate the mobile renderer's fused operations. Other rounding
orders and extreme scales can change coverage near half-pixel boundaries.

The 48 nearest grids compare 49,152 samples across clamp, repeat and mirror.
Ten linear grids check 10,240 samples across mirrored tiles and tinted ramps.
`canvas::filter_precision(session.vendor_id)` selects the empirical profile.
RTX rounds UVs down to 21 fractional bits, or 22 if either dimension exceeds
8192. Iris Xe (the default) truncates toward zero to 22. Both use eight fractional
bits per linear weight. RTX also rounds their product to eight bits
and the filtered RGBA8 sample to 16 bits per channel before tinting.
Other devices and interpolated UVs near boundaries can differ.

| Adapter | Frame stream SHA-256 |
| --- | --- |
| Intel Iris Xe | `56bd0533bac5266c712a6fe934dc49f4f9ccdfa4b8dc7d8a2121e4c5aff28894` |
| NVIDIA RTX 4090 Laptop | `fdb9373fcee462384696cdd4e5b8b44166ddea501bc1926babb2f0da1bf38bbc` |
