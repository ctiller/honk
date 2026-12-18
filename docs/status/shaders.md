# Shader lowering

`honkc/be/shader/` emits SPIR-V 1.3 from checked Honk vertex and fragment
programs through `std::lower::SpirV`. The interface and emission demands are
in `honkc/demand/be_shader.honk`. Shaders use ordinary parameters, returns,
locals, helpers and structured control flow; entry names are unrestricted.

Current scope is 32-bit scalars, fixed arrays and structs. A vertex or
fragment program can declare one capability generic `U: gpu::Uniform<T>`,
write `/ { U }` and read `U::get()` directly in the entry. Bind it with
`lower(p<gpu::PushConst<T>>)` under `lower::SpirV`. For CPU comparison,
run `p<gpu::Uniform<T>>.build(...).run()` under `gpu::HostUniform<T>(value)`.
See the [canvas shaders](../../ports/godot/shaders.honk).

The GPU entry copies the immutable block into a value. It supports packed
nonempty structs and fixed arrays of f32, u32 and i32 through 128 bytes.
An entry may also declare one `S: gpu::ReadStorage<T>` and read
`S::slice()`. Bind it to `gpu::ReadStorageBuf<T, Set, Binding>` with literal
u32 coordinates, or run with `gpu::HostReadStorage<T>(data)` on the CPU.
The Vulkan module stores each packed element as 1 to 1,024 words in a
non-writable runtime array. A helper can take the slice and check
`if index < (data.len as! u32)` before indexing with a u32. The device reads the
length from the descriptor. Unchecked float-to-32-bit-integer conversion
uses the binary32 significand and exponent to implement wrapping.

Uniform references escaping the entry, tagged bindings, multiple resources
of the same kind, writable storage, uniform buffers, compute and DX12
are unimplemented.
The [Vulkan runtime prototype](graphics.md)
draws these shaders through an injected Honk graphics capability.
Devices must support `VK_KHR_shader_float_controls` with f32 signed-zero,
infinity and NaN preservation and round-to-nearest-even. Subnormal flushing
remains permitted. Float values travel through locals and calls as integer
bits; division uses integer significands to round once to binary32.

Checks from the repository root:

```
python honkc/be/shader/check.py --honkc build/honkc.exe --device 0
python honkc/be/shader/check.py --honkc build/honkc.exe --device 1
python honkc/be/shader/division_check.py --honkc build/honkc.exe
build/honkc.exe run honkc/cg/testdata/windows_exports/callback.honk
build/honkc.exe build --trust=unverified honkc/driver/process_test.honk -o build/process_test.exe
build/process_test.exe
```

On Windows x64 the [native process test](../../honkc/driver/process_test.honk)
exited 0 at `-O0`, `-O1` and `-O2`. All nine shader, six uniform and
15 read-only storage rejection cases passed. These checks used
`honkc` from `1ad4e4c26` with this tree's [process runtime](../../crates/honk0/src/runtime/os_process.rs)
in both the bootstrap compiler and `honkc`.

The resource checks cover effect rows, resolved element types and array
dimensions, read-only uniform fields and elements, writable copies,
a maximum-size mixed numeric push block and a helper that reads a storage
slice with an out-of-range fallback. Both stages of the [canvas port](../../ports/godot/README.md)
passed `spirv-val` and the Godot comparison at all three optimization levels.

Earlier baseline results include 1,034 interface checks, nine rejection cases and 27 renders
(nine programs at three optimization levels), each comparing 64 pixels with
the same Honk fragment program executed on the CPU. All channel errors were
zero on Intel Iris Xe and NVIDIA RTX 4090 Laptop using native Windows
`honkc`. Array and nested-struct equality and inequality, NaNs, signed zero
and cancellation requiring separate arithmetic rounding are included, along
with literal rounding and division boundaries. A separate 64-case division
check compared raw result bits on both devices at all three optimization
levels; NaNs were compared by quiet-NaN class, allowing payload differences.
The two-array parameter regression also passes
`spirv-val` at each optimization level. The Windows callback returned the
expected 42 in the earlier host-support check.
SPIR-V validation and the Vulkan validation layer are required by the runner.

The earlier four-program check passed Mesa llvmpipe (LLVM 20.1.2, Mesa 25.2.8) with
`LP_NATIVE_VECTOR_WIDTH=128 MESA_SHADER_CACHE_DISABLE=true`. Its default
256-bit configuration differs in one channel of the loop case; the check
reports that as a failure.

Full honkc acceptance on Windows remains unestablished. The last Linux run
reported 25 failures; those cases produced identical exit statuses and
diagnostics with the pre-change compiler.
