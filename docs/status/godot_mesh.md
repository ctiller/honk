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
returns -1. Share the ID between instances. Pass `spatial::mesh_node(instance)` to
`spatial::create` and attach with `canvas::add_child`. Update the resource
ID, opaque sRGB albedo, texture or cull mode with `spatial::set_instance`.
Mesh ID -1 removes the surface without detaching the node.

`spatial::render_scene` uses the [active camera](godot_3d.md#camera3d)
and draws attached, visible instances with clockwise fronts and shared
reverse depth. It clears to transparent black even without a camera.
Each mesh supports one opaque unshaded triangle surface.

[`spatial::add_primitive`](../../ports/godot/primitive_mesh.honk) and the
[loader](../../ports/godot/mesh_text.honk) support BoxMesh, PlaneMesh,
QuadMesh, SphereMesh, CylinderMesh and CapsuleMesh. The limit is 1,048,576
positions per primitive and per packed instance, counting shared meshes once.
Use nonnegative subdivisions and at least four radial segments. Spheres
need positive radius and rings. Capsule height must cover the diameter.
Text assignments adjust the other dimension in order.

[`spatial::surface_get_arrays`](../../ports/godot/mesh_attributes.honk)
fills `MeshArrays` with positions, indices and available channels.
Normals and signed tangents use octahedral packing. Normals without
tangents generate them automatically. Colors clamp to [0, 1] and
truncate to RGBA8. UV and UV2 retain binary32 precision.
Primitives include normals, tangents, UV and optional [UV2](../../ports/godot/lightmap_uv.honk)
via `add_uv2` and `uv2_padding` at the default texel size of 0.2.
Custom arrays are available programmatically. Serialized ArrayMesh
surfaces and multiple surfaces per mesh are unsupported.

## Materials

Embedded and external StandardMaterial3D resources require `shading_mode = 0`
when active. Use normalized albedo and disabled transparency.
`material_override` takes priority over `surface_material_override/0`,
then the mesh material. Assign the mesh before its surface override.
Instances copy active materials.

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
anisotropy, live material edits, lighting and shadows are unsupported.

After `vulkan::prepare`, `spatial::color_precision(session.vendor_id)`
selects Fraction4 on GeForce and Fraction8 on Iris Xe. Mobile linear
RGB10 and sRGB conversion use `canvas::ColorMath` and shader arithmetic.
Arbitrary colors, filtering, UV boundaries, coplanar ties and clipping
boundaries may differ.

## Comparison

```powershell
py ports/godot/mesh_3d_fingerprint.py --honkc build/honkc-godot.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
```

The [mesh comparison](../../ports/godot/mesh_3d_fingerprint.py) uses Godot
4.7.2 mobile, `honkc --trust=unverified` and `spirv-val` on Windows x64.
On Intel Iris Xe and GeForce RTX 4090 Laptop at `-O0`, `-O1` and `-O2`,
428 offscreen 48×32 RGBA8 frames, all 2,141 programmatic surface
readbacks and all 83 packed scene traces matched exactly. Packed
traces include surface arrays, shared mesh IDs, active albedo
RGB and culling. In the additional filtered midtone frame, 266 RGB
channels on Iris Xe and 610 on GeForce differed by one code. Alpha
matched exactly.
