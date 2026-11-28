# `05.6` both bans and allows `with` of GPU-only handlers around `lower(p)`

Targets §5.3 (`docs/design/05.3-compiled-code-and-lower.md`, "Row binding
and diagnostics") specializes `p` against "any zero-value-parameter named
`handler`s installed by `with` around `lower(p)` for capabilities in `p`'s
specialized row", which includes `std::gpu::StorageBuf<T, Set, Binding>`
and the other buffer handlers.

Targets §5.6 (`docs/design/05.6-targets-and-shaders.md`, "GPU binding times
and `std.gpu`", item 2) says `StorageBuf`, `ReadStorageBuf`, `UniformBuf`,
and `PushConst` "are GPU-only (`with`, `.build(...)`, or CPU-reached
specializations—`main`, `export fn`, workers, globals, CPU `lower`—fail
`typecheck`)".

Two readings of
`with std::gpu::StorageBuf<f32, 0, 1> { with std::lower::SpirV { lower(p) } }`
for `program p() / { std::gpu::Storage<f32> }`:

* (a) any `with` of these handlers fails `typecheck`, so buffers bind only
  as capability generic arguments (`lower(p<std::gpu::StorageBuf<f32, 0, 1>>)`);
* (b) only a `with` reached on the CPU fails, and a `with` around a GPU
  `lower(p)` binds `p`'s row as §5.3 describes.

`honkc` lowers no GPU target yet and implements neither; `WorkgroupSize`
is unaffected (§5.6 allows it via `with`).
