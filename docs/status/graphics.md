# Vulkan graphics prototype

The Windows x64 offscreen runtime uses Honk shaders, an injected
`graphics::Graphics` capability and a separate `native_memory::Memory` effect.
It calls the system Vulkan loader and Windows APIs without a C wrapper library
or new foreign function-pointer syntax. Existing honkc runtime dependencies
are unchanged.

Current limits: RGBA8 UNORM, triangle lists without vertex buffers, extents
1..4096 per axis, and compiler-produced compatible shaders without resources.
Draws support normalized clear colors, framebuffer-intersected pixel clips,
and replacement, straight-alpha or premultiplied-alpha source-over blending.
Devices and pipelines are recreated per draw. Windowing, presentation, Linux
bindings, DX12 and WebGPU are unimplemented.
Devices must support `VK_KHR_shader_float_controls` with f32 signed-zero,
infinity and NaN preservation and round-to-nearest-even.

Demands are in `stdlib/std/graphics/demand.honk`,
`stdlib/std/graphics/vulkan/demand.honk`, `stdlib/std/os/memory/demand.honk`
and `honkc/demand/be_shader.honk`. Output-size and successful-close
postconditions have runtime checks. Foreign-memory obligations are trusted;
device-loss and indeterminate-wait paths have not been induced on hardware.

Run from the repository root with native Windows honkc:

```
python honkc/be/shader/graphics_check.py --honkc build/honkc.exe
```

Last result: all eighteen O0/O1/O2 checks passed; GPU runs used Vulkan validation.
Both 8x8 and 16x4 images matched CPU execution exactly on Intel Iris Xe and
NVIDIA RTX 4090 Laptop. All 33 native allocation failure points cleaned up,
and failed draws preserved output. `cargo test --workspace` and Clippy passed.
Clip intersection and invalid-clear rejection passed. Both devices matched
overlapping alpha blends and pre-blend source clamping; RGBA8 blend checks
allow one byte of rounding variation.

The complete example is `honkc/be/shader/testdata/graphics/render.honk`.
