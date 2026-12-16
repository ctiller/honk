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
reverse depth. [Render layers](godot_lighting.md#render-layers) control
camera visibility and which lights reach each instance. The renderer
clears to transparent black even without a camera.
Each surface uses an opaque material. Direct instances default to unshaded.

Set `visibility_range_begin` and `visibility_range_end` on a MeshInstance3D
to limit drawing by distance from the camera to the world bounds center.
Each limit defaults to zero (off). In Honk, edit `Node3D.visibility_range`
with `spatial::apply_node`. Use finite `begin`, `end`, `begin_margin` and
`end_margin`. The margins correspond to `visibility_range_begin_margin`
and `visibility_range_end_margin`.

With `visibility_range_fade_mode = 0` (`RangeFade.Disabled`), positive
margins narrow the interval for entry and widen it for exit. The scene
tree keeps this history for one viewport. Changing the mesh's layer
mask resets its history. Reassigning the same mask preserves it.
Modes 1 and 2 (`SelfFade` and `Dependencies`) use the wider interval
even on entry. Mobile draws the mesh opaquely. Use
[visibility parents](godot_3d.md#visibility-parents) to switch levels of detail.
Rounding of transformed bounds can shift the transition near a limit.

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
blend shapes and per-surface index levels of detail are unsupported.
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

StandardMaterial3D and ORMMaterial3D support unshaded (`shading_mode = 0`)
or per-pixel lighting (`shading_mode = 1`). Use normalized albedo and
disabled transparency. Lit surfaces need normals. A missing material
selects [mobile's gray fallback](godot_lighting.md#shading).
An unassigned surface without normals fails to load. Explicit lit
materials on such surfaces can be replaced before drawing.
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
start at UV (0, 0). Opaque surfaces ignore albedo and tint alpha.

`vertex_color_use_as_albedo` multiplies texture and tint by interpolated
vertex RGB. Missing colors default to white. `vertex_color_is_srgb`
decodes RGB before interpolation. Both properties default to false.

For direct use, pass a [scene texture ID](../../ports/godot/scene_texture.honk)
in `MeshInstance3D.image` with `spatial::AlbedoTexture`. Supply normalized
sRGB texels. Shared textures, transforms, materials, normal gradients and the color table
must fit together in 128 MiB. Atlas views, HDR, mipmap generation,
anisotropy and live material edits are unsupported.

See [linear channel maps](godot_maps.md), [3D lighting](godot_lighting.md) and
[vertex transforms](godot_lighting.md#vertex-transforms).

## Comparison

```powershell
py ports/godot/mesh_3d_fingerprint.py --honkc build/honkc-godot.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
```

The [mesh comparison](../../ports/godot/mesh_3d_fingerprint.py) uses Godot
4.7.2 mobile, `honkc --trust=unverified` and `spirv-val` on Windows x64.
On Intel Iris Xe and GeForce RTX 4090 Laptop at `-O0`, `-O1` and `-O2`,
2,187 surface readbacks and 1,287 packed scene traces matched exactly.
Traces include surface names and arrays, shared mesh IDs, active albedo RGB,
culling and a fallback flag. Of 1,679 offscreen 48×32 RGBA8 frames,
1,635 matched exactly on Iris Xe and 1,637 on GeForce.
Of 121 [map cases](godot_maps.md#comparison), 117 matched exactly on each GPU.
The filtered midtone frame and all 174 [emission cases](../../ports/godot/emission_cases.py)
matched exactly, including both UV sets and a 256-code grayscale ramp
with nearest and bilinear filtering at 27 energy levels.
All 236 [vertex transform and bounds cases](../../ports/godot/billboard_cases.py)
matched exactly, including 36 frustum aspect comparisons.
All 161 [visibility parent frames](../../ports/godot/visibility_cases.py)
matched exactly, including three-level chains and live link edits.
All 70 [render layer scenes](../../ports/godot/layer_cases.py) matched
exactly, including cameras and lights using the high mask bits.
All 99 [light selection cases](../../ports/godot/budget_cases.py) matched
exactly, including shared meshes under different lights and 257 local lights.
All 126 [distance cases](../../ports/godot/distance_cases.py) matched exactly,
including off-axis lights, zero-length fades, layer edits and camera reversals.
32 scenes use [Godot-saved meshes](../../ports/godot/save_mesh_cases.gd),
including [mixed compression, repeated dictionary keys and indices 65,535
and 65,536](../../ports/godot/saved_cases.py).
In four curved
[directional lighting cases](../../ports/godot/directional_cases.py),
123 RGB channels on Iris Xe and 180 on GeForce differed by one code.
Of 51 [positional light cases](../../ports/godot/local_light_cases.py),
49 matched exactly per device. Both differed by one code on a tilted
perspective view. Iris Xe also differed on a nearby point light and
GeForce on a sphere, for 21 and 9 differing RGB channels respectively
across the two frames.

Of 71 [material cases](../../ports/godot/material_cases.py), 37 matched
exactly on Iris Xe and 39 on GeForce. Respectively 2,889 and 3,191 RGB
channels differed. All five smooth highlight cases matched the reference
coverage on both devices.
The largest differences (four and five codes) were single linear steps
between dark sRGB levels 18 and 22 or 13 and 18. Above level 70, differences over one code
occurred only on spheres. Alpha matched exactly throughout. These bounds apply to the comparison scenes only.
