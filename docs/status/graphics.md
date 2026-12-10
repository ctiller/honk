# Vulkan graphics prototype

The Windows x64 offscreen runtime uses Honk shaders and injected
`graphics::Graphics`, `vkdriver::Driver` and `native_memory::Memory` effects.
It calls the system Vulkan loader and Windows APIs without a C wrapper library
or new foreign function-pointer syntax. Existing honkc runtime dependencies
are unchanged.

Current limits: RGBA8 UNORM, triangle lists, extents 1..4096 per axis, and
compiler-produced compatible shaders without resources. Geometry can use
generated vertices or one interleaved vertex stream with bounded draw ranges.
Streams support scalar and vector f32/u32/i32 attributes and RGBA8 UNORM.
Draws support normalized clear colors, framebuffer-intersected pixel clips,
and replacement, straight-alpha or premultiplied-alpha source-over blending.
Buffers, devices and pipelines are recreated per draw. Indexed draws, textures,
resource bindings, windowing, presentation, Linux bindings, DX12 and WebGPU
are unimplemented.
Separate index-stream validation supports little-endian u16/u32 values,
selected subranges and signed base offsets.
Devices must support `VK_KHR_shader_float_controls` with f32 signed-zero,
infinity and NaN preservation and round-to-nearest-even.

Demands are in `stdlib/std/graphics/demand.honk`,
`stdlib/std/graphics/geometry_demand.honk`,
`stdlib/std/graphics/vulkan/demand.honk`,
`stdlib/std/graphics/vulkan/driver_demand.honk`, `stdlib/std/os/memory/demand.honk`
and `honkc/demand/be_shader.honk`. Output-size, successful-close and range
postconditions have runtime checks. Foreign-memory obligations are trusted;
device-loss and indeterminate-wait paths have not been induced on hardware.

Run from the repository root with native Windows honkc:

```
python honkc/be/shader/graphics_check.py --honkc build/honkc.exe
```

Last result: all thirty-six O0/O1/O2 checks passed; GPU runs used Vulkan validation.
Both 8x8 and 16x4 images matched CPU execution exactly on Intel Iris Xe and
NVIDIA RTX 4090 Laptop. Host-allocation sweeps cleaned up all 33 generated-draw
and 35 vertex-stream failure points; failed draws preserved output.
Injected driver failures covered all 18 generated-draw and 22 vertex-stream
creation, allocation, binding and mapping calls on each GPU. Failed outputs
were not released as handles; successful allocations were released once.
`cargo test --workspace` and Clippy passed.
Clip intersection and invalid-clear rejection passed. Both devices matched
overlapping alpha blends and pre-blend source clamping; RGBA8 blend checks
allow one byte of rounding variation.
Both devices passed all thirteen vertex formats, component defaults, packed
attributes, nonzero first vertices, clipping and empty draw ranges.

The complete example is `honkc/be/shader/testdata/graphics/render.honk`.
