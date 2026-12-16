# Godot 4.7.2 clearcoat

[StandardMaterial3D and ORMMaterial3D](godot_mesh.md#materials) support
clearcoat under directional, omni and spot lights in opaque per-pixel
shading. The coating is off by default. Unshaded materials ignore it.

```ini
clearcoat_enabled = true
clearcoat = 0.75
clearcoat_roughness = 0.25
```

* `clearcoat` is the strength from zero to one (default one).
* `clearcoat_roughness` ranges from zero to one (default 0.5).
  Low values give a tighter highlight.
* `clearcoat_texture` takes a single-level RGBA8 PNG with the albedo
  filter, repeat and UV1 transform. Linear red multiplies strength
  and linear green multiplies roughness. The shader ignores blue
  and alpha after [PNG alpha edge repair](godot.md).
  Missing textures and `null` give white.

The [clearcoat highlight](../../ports/godot/mesh_clearcoat.honk) follows
the interpolated vertex normal. Normal and detail maps affect the base.
The coating remains visible at zero base roughness and with base specular
disabled. Light specular gain applies to the coating. The base GGX
reflectance accounts for the coat's refractive index of 1.5. Ordinary
diffuse and GGX light receive a Fresnel transmission factor. Rim light,
backlighting, toon highlights and emission are independent of this factor.

## Honk

The graphics code is idiomatic Honk that matches Honk's specs.
Set [`MeshInstance3D.maps.clearcoat`](../../ports/godot/node_3d.honk)
to a `spatial::Clearcoat` with `enabled`, `strength`, `roughness` and
`texture` (scene texture ID or −1). Resource I/O uses `tscn::Resources`.
The [mesh shaders](../../ports/godot/mesh_shaders.honk) use the
[§5.6 capabilities](../design/05.6-targets-and-shaders.md) `gpu::Uniform`
for projection and `gpu::ReadStorage` for material, texture and light data.

## Comparison

See the [mesh comparison command](godot_mesh.md#comparison).
Run the [host probe](../../ports/godot/clearcoat_test.honk) with
`build/honkc-graphics-pipe.exe run ports/godot/clearcoat_test.honk`.

Of [97 clearcoat scenes](../../ports/godot/clearcoat_cases.py),
26 matched exactly per GPU. On Iris Xe, 2,029 pixels differed.
On GeForce, 2,317 differed. Alpha matched throughout.
Differences spanned at most one output step, up to seven sRGB
levels between 6 and 13 in the shadows and one level above 70.
At the white limit, nine channels differed between 254 and 255
on Iris Xe and 13 on GeForce. These results apply to the comparison
scenes only.
