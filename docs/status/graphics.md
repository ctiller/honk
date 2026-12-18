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
replacement, straight-alpha or premultiplied-alpha source-over blending,
addition, subtraction and multiplication. Indexed triangle lists can
switch modes and clips at strictly increasing triangle boundaries relative to
the first index. `BlendChange.scissor` keeps the current clip by default.
`ClipChange.Set` replaces it, including a reset to `Clip.Full`.
Each distinct mode uses one pipeline in the same pass. Only draws with
clip changes use dynamic scissors through `vkdriver::Driver`.
Depth testing and face culling are off by default. `Depth.Reverse` adds
a D32_SFLOAT attachment cleared to zero, with greater-or-equal comparison
and depth writes. The device must support this depth format. `Cull.Back`
keeps clockwise triangles in framebuffer coordinates with y increasing
downward. `Cull.Front` keeps the opposite winding.

A Vulkan session creates fresh buffers for each draw. It keeps its
instance, device and queue after a successful readback. Optional
`vulkan::prepare` returns the adapter name and vendor ID before drawing.
Adapter or validation changes and missing index features restart the device.
Retries clean up failed frames.

A session supports pipeline and layout reuse across consecutive draws
on one device. The SPIR-V bytes, vertex layout, target size, depth,
culling, scissor mode, static clip, push constant size and storage
binding must match. Only blend modes present in the retained group
are available for reuse. Geometry, dynamic clips, uniform values and
storage contents may change. Input slices need only live through the
call. Session memory includes space for the largest shader and vertex
layout inputs seen. A successful `prepare` drops the pipelines.
`CompletionUnknown` preserves resources until completion or device loss.

Hardware image samplers, windowing, presentation, Linux bindings, DX12
and WebGPU are unimplemented.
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
and 35 vertex-stream failure points, plus 36 for u32 indexed draws and
40 for three pipelines and 41 with dynamic scissors. Failed draws preserved
output. Injected driver failures covered all 18 generated-draw,
22 vertex-stream and 26 u16 indexed-draw creation, allocation, binding and
mapping calls on each GPU, plus 28 for three pipelines. Failed outputs
were not released as handles; successful allocations were released once.
The read-only buffer sweep also passed at `-O0` on both devices, covering
25 driver failure points including descriptor creation and allocation.
With reverse depth, indexed geometry, storage and three pipelines,
the sweep covers 39 driver failure points. The indexed native allocation
sweep covers 36 points without depth and 38 with it. The coverage test
switches depth off and on, checks fragments at the clear depth and
switches from back to front culling.

The pipeline reuse code is idiomatic Honk that matches Honk's specs.
Shaders can use the same `gpu::Uniform` and `gpu::ReadStorage` capabilities
on the host and with section 5.6 SPIR-V handlers.
[Session and pipeline reuse](../../honkc/be/shader/testdata/graphics/session_reuse.honk)
passed at all three optimization levels on both adapters.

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

See [Godot canvas](godot.md) and [3D meshes](godot_3d.md) for engine fingerprints.
