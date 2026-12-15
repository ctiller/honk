# Godot 4.7.2 mesh rendering

The graphics code is idiomatic Honk that matches Honk's specs.
The [mesh shaders](../../ports/godot/mesh_shaders.honk) use the
[§5.6 capabilities](../design/05.6-targets-and-shaders.md) with a
64-byte projection push constant through `gpu::Uniform` and a read-only
buffer through `gpu::ReadStorage` at set 0, binding 3. The same Honk programs
run with [host handlers](../../ports/godot/mesh_3d_test.honk).
Project reads use `tscn::Resources`, file I/O uses `Fs`, and rendering
uses `graphics::Graphics`.

## Surfaces

Create a scene-local [ArrayMesh](../../ports/godot/mesh_render.honk) with
`spatial::add_mesh(scene, points, indices)` for indexed positions or
`spatial::add_mesh_from_arrays(scene, arrays)` for a `MeshArrays` surface.
Use finite local xyz positions and zero-based u32 triangle indices.
An empty index array in `MeshArrays` groups consecutive vertices into
triangles. Optional arrays need one finite entry per vertex. Invalid input
returns -1 on creation. Append with `spatial::add_surface_from_arrays(scene, id, arrays)`.
This returns false on invalid input or after 256 surfaces.
Share the ID between instances. Pass `spatial::mesh_node(instance)` to
`spatial::create` and attach with `canvas::add_child`. Update the resource
ID, opaque sRGB albedo, texture or cull mode with `spatial::set_instance`.
This replaces the settings on all surfaces. Mesh ID -1 clears the mesh.

`spatial::render_scene` uses the [active camera](godot_3d.md#camera3d)
and draws attached, visible instances with clockwise fronts and shared
reverse depth. It clears to transparent black even without a camera.
Each surface uses an opaque material. Direct instances default to unshaded.

[`spatial::add_primitive`](../../ports/godot/primitive_mesh.honk) and the
[loader](../../ports/godot/mesh_text.honk) support BoxMesh, PlaneMesh,
QuadMesh, SphereMesh, CylinderMesh and CapsuleMesh. The limit is 1,048,576
positions per primitive and per packed instance, counting shared meshes once.
Use nonnegative subdivisions and at least four radial segments. Spheres
need positive radius and rings. Capsule height must cover the diameter.
Text assignments adjust the other dimension in order.

[`spatial::surface_get_arrays`](../../ports/godot/mesh_attributes.honk)
fills `MeshArrays` with positions, indices and available channels.
Normals and signed tangents use octahedral packing. Programmatic arrays
with normals generate missing tangents. Colors clamp to [0, 1] and
truncate to RGBA8. Uncompressed UV and UV2 retain binary32 precision.
Primitives include normals, tangents, UV and optional [UV2](../../ports/godot/lightmap_uv.honk)
via `add_uv2` and `uv2_padding` at the default texel size of 0.2.

The [ArrayMesh loader](../../ports/godot/array_mesh_text.honk) reads
embedded and external text resources in formats 3 and 4. It accepts
version 2 triangle surfaces, including the dynamic update
flag. Use ResourceSaver field types, finite positions and UVs, and
PackedByteArray data with bytes in [0, 255] or valid base64. Repeated
integer fields and buffers take their last value. Indices are 16-bit through 65,536
positions per surface and 32-bit above that. Custom channels, skinning,
blend shapes, levels of detail and bounds-based culling are unsupported.
Use `spatial::surface_count`, `spatial::surface_get_name`
and the optional final surface index of `surface_get_arrays` to inspect a mesh.

### Attribute compression

Use `Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES` in Godot or pass `true` as the
last argument of `add_mesh_from_arrays` or `add_surface_from_arrays`.
[Compressed surfaces](../../ports/godot/mesh_compression.honk) retain
16-bit positions and UVs. The vertex shader reads bounds and UV scales
through `gpu::ReadStorage`. Tangents require normals. Their frame uses
an octahedral axis and a 16-bit angle including handedness.

As in Godot 4.7.2, a compressed surface without normals renders but
returns an empty position channel in `surface_get_arrays`. Keep the
original positions if you need them. Use finite bounding extents and
UV scales. Rotations near quantization boundaries may round differently.

## Materials

Active StandardMaterial3D resources can use unshaded (`shading_mode = 0`)
or per-pixel Lambert (`shading_mode = 1`, `diffuse_mode = 1`,
`specular_mode = 2`). Use normalized albedo and disabled transparency.
`material_override` takes priority over `surface_material_override/N`,
then the material on surface N. Assign the mesh before its zero-based
surface overrides. Instances copy active materials. Read these settings
with `spatial::surface_instance(scene, node, index)`. Use
`spatial::set_surface_instance(scene, node, index, settings)` to update one
surface on that node, keeping its mesh ID.

Set `albedo_texture` to a single-level RGBA8 PNG or `null`.
`texture_filter` 0 and 2 use nearest, 1 and 3 use bilinear.
The defaults are 3 and `texture_repeat = true`. Disabling repeat clamps
to edges. The x and y components of `uv1_scale` and `uv1_offset` apply
to primary UVs before perspective interpolation. Position-only meshes
start at UV (0, 0). Opaque materials ignore texture and tint alpha.

`vertex_color_use_as_albedo` multiplies texture and tint by interpolated
vertex RGB. Missing colors default to white. `vertex_color_is_srgb`
decodes RGB before interpolation. Both properties default to false.

For direct use, pass a [scene texture ID](../../ports/godot/scene_texture.honk)
in `MeshInstance3D.image` with `spatial::AlbedoTexture`. Supply normalized
sRGB texels. Shared textures, transforms, materials and the color table
must fit together in 128 MiB. Atlas views, HDR, mipmap generation,
anisotropy and live material edits are unsupported.

### Directional lighting

Attach up to eight visible [DirectionalLight3D](../../ports/godot/node_3d.honk)
nodes. Light travels along local −Z. Scale starts disabled. Use
`light_color` (normalized sRGB), `light_energy` (nonnegative, up to
65504/π) and `light_negative` to subtract a light's contribution.
The defaults are white, 1 and false. In Honk, use
`spatial::directional_node(light)` and `spatial::set_directional(scene, id, light)`.

Set `MeshInstance3D.shading` to `spatial::Shading.Lambert` for diffuse
lighting. In text resources, enable `emission_enabled` to add normalized
sRGB `emission` with `emission_energy_multiplier` in [0, 65504].
In Honk, set `emission` and `emission_energy` directly. Without lights
only emission contributes. Unshaded surfaces ignore both.

The vertex shader transforms decoded normals by the model basis followed
by the orthonormal view basis. Like Godot mobile, it uses the model's
inverse transpose in place of the model basis only when the ratio of
shortest to longest world basis column is below 0.999. This distinction
matters under shear, including rotation beneath a scaled parent.
The fragment shader normalizes the interpolated direction, accumulates
signed diffuse light, multiplies by linear albedo and adds emission.
Both read per-draw data through `gpu::ReadStorage`. With an active camera,
excess visible lights return `InvalidGeometry`. Lit surfaces also return
it for missing normals, a world transform rejected by `affine_inverse`
or a nonfinite normal matrix. The inverse checks a binary32 determinant
before applying the view. Nearly dependent axes can lose precision.
Use the default environment. Burley diffuse, specular reflections, shadows,
other light types, light masks and physical units are unsupported.

After `vulkan::prepare`, `spatial::color_precision(session.vendor_id)`
selects Fraction4 on GeForce and Fraction8 on Iris Xe. Mobile linear
RGB10 and sRGB conversion use `canvas::ColorMath` and shader arithmetic.
For sRGB8 textures the Fraction8 profile models the Iris Xe sampler
with a 10-bit input and a 14-bit lookup expanded to 16 bits. Vertex
colors and material tints retain their own sRGB conversion.
Arbitrary colors, filtering, UV boundaries, coplanar ties and clipping
boundaries may differ. The shader rounds the accumulator after each
light. Positive overflow maps to black on GeForce and white on Iris Xe.
Four frontal white lights at energy 16,395 already produce that split
on white. A channel whose linear albedo rounds to binary16 zero
multiplies overflowed diffuse light to give black on both adapters.
For predictable colors keep the sum of light energies and
emission well below 65,504. Near overflow or cancellation, rounding
or changing the accumulation order can reverse black and white.
Interpolated normals can also shift the result by several RGB codes.

## Comparison

```powershell
py ports/godot/mesh_3d_fingerprint.py --honkc build/honkc-godot.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
```

The [mesh comparison](../../ports/godot/mesh_3d_fingerprint.py) uses Godot
4.7.2 mobile, `honkc --trust=unverified` and `spirv-val` on Windows x64.
On Intel Iris Xe and GeForce RTX 4090 Laptop at `-O0`, `-O1` and `-O2`,
565 offscreen 48×32 RGBA8 frames, 2,187 programmatic surface readbacks
and 178 packed scene traces matched exactly. Traces include surface
names and arrays, shared mesh IDs, active albedo RGB and culling.
Fourteen scenes use [Godot-saved meshes](../../ports/godot/save_mesh_cases.gd),
including [mixed compression, repeated dictionary keys and indices 65,535
and 65,536](../../ports/godot/saved_cases.py).
The filtered midtone frame also matched exactly on Iris Xe. GeForce
differed by one code in 610 RGB channels. In four additional curved
[directional lighting cases](../../ports/godot/directional_cases.py),
123 RGB channels on Iris Xe and 180 on GeForce differed by one code.
Alpha matched exactly throughout.
