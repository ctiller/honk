# Godot 4.7.2 rim lighting and backlighting

Both [opaque materials](godot_mesh.md#materials) support these effects
with per-pixel shading. They require a light paired with the mesh.
Unshaded materials ignore both. Use single-level RGBA8 PNGs with the
albedo filter, repeat and UV1 transform. The textures use linear values.

## Rim lighting

Set `rim_enabled = true`. A light can contribute even from behind.
At roughness one the rim covers the surface. Decreasing roughness
concentrates it at grazing view angles. The
[shader](../../ports/godot/mesh_diffuse.honk) uses the normal after
normal and detail mapping and the filtered roughness. It raises
one minus the clamped view cosine to the power
`16 * (1 - roughness)`, with a minimum base of 0.0001.

* `rim` controls strength from zero to one (default one).
* `rim_tint` blends white toward the surface albedo from zero to
  one (default 0.5).
* `rim_texture` multiplies strength by red and tint by green.
  Missing textures and `null` give white.

The result enters the diffuse accumulator before the ordinary albedo
multiply. Full tint therefore applies albedo twice.

## Backlighting

Set `backlight_enabled = true`. The material adds the linear RGB
of `backlight_texture` to the decoded sRGB property `backlight`.
Both default to black. Neither alpha channel contributes.

For each light, the shader weights this sum by the difference between
the full Lambert response and the material's diffuse response.
For Lambert, white backlighting fills in the light lost as the surface
turns away. The other [diffuse modes](godot_lighting.md#shading)
use their own responses in the subtraction.

Both effects follow light color, sign and local attenuation.
Metallic and direct light occlusion reduce the diffuse contribution.
Neither effect contributes to emission.

## Honk

The graphics code is idiomatic Honk that matches Honk's specs.
Set `MeshInstance3D.maps.rim` to a `spatial::RimLight` with `enabled`,
`strength`, `tint` and `texture`. Use a `spatial::Backlight` with
`enabled`, `color` and `texture` for `maps.backlight`. The
[settings](../../ports/godot/node_3d.honk) take normalized color and
scene texture IDs, with −1 for no texture.

Resources load through `tscn::Resources`. The [mesh shader programs](../../ports/godot/mesh_shaders.honk)
use `gpu::Uniform` for the projection and `gpu::ReadStorage` for material
and light data under [§5.6](../design/05.6-targets-and-shaders.md).
The [host test](../../ports/godot/diffuse_test.honk) runs both programs
with the same texture in both roles.

## Comparison

The [101 rim and backlight cases](../../ports/godot/diffuse_cases.py) include the four
diffuse modes, directional, omni and spot lights, negative lights,
both material types, a sphere and a perspective view. The
[mesh comparison](godot_mesh.md#comparison) matched 92 frames exactly
on Iris Xe and 89 on GeForce. Both matched every backlight sampler
case and all three dim omni cases. Alpha matched throughout.

Iris Xe differed at 229 pixels and GeForce at 166. The comparison
limits differing pixels per scene. It allows one RGB level per
channel and counts larger steps separately. The largest step was
between zero and six on an opaque pixel, the first nonzero mobile
conversion step. This occurred once on Iris Xe with a normal map
and four times on GeForce on the sphere. Interpolation, the rim
exponent and half-precision lighting can produce larger differences
outside these scenes.

### Rear light and normal depth

Another 18 controls use a bright front or rear light without GGX.
They compare base, detail and combined normal maps at unit depth
and the neighboring binary16 values. Both GPUs matched every pixel.

Two more scenes use a rear light at energy 0.25, a normal map and
GGX at roughness 0.6. At (24,18) on the quad, the plain material
gives black on GeForce and white on Iris Xe. Adding both effects
gives RGB (191,203,185) on GeForce and white on Iris Xe. Honk and
Godot agree at that pixel on each GPU.

With both effects, seven pixels on GeForce and 22 on Iris Xe
differed by one level per affected channel. Without them, two
pixels on GeForce and 22 on Iris Xe differed, with a maximum
grayscale step of six on GeForce and five on Iris Xe. The comparison
checks each larger step separately. Alpha matched, as did the
locations of all RGB channels at 255.
