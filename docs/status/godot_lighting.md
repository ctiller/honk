# Godot 4.7.2 mobile mesh lighting

## Light nodes

The [light nodes](../../ports/godot/node_3d.honk) start with scale
disabled. Use `light_color` (normalized sRGB), `light_energy` (nonnegative, up to
65504/π) and `light_negative` to subtract a light's contribution.
The defaults are white, 1 and false.

`light_specular` scales the highlight. The directional default is 1.
Omni and spot lights default to 0.5 and apply twice the specified value.
Use `specular` on either Honk light struct. The input range is [0, 32752]
for local lights and [0, 65504] for directional lights.

* DirectionalLight3D shines along local −Z. Use
  `spatial::directional_node(light)` and `spatial::set_directional(scene, id, light)`.
  Set `sky_mode` to 0 (Both, the default), 1 (LightOnly) or 2 (SkyOnly).
  In Honk use the corresponding `spatial::SkyMode` value. LightOnly skips
  the sky. SkyOnly skips direct lighting and mesh [fog](godot_fog.md#sun-scattering).
* OmniLight3D emits in every direction. Set `omni_range` (default 5)
  and `omni_attenuation` (default 1).
* SpotLight3D shines in a cone around local −Z. It has the same defaults
  for `spot_range` and `spot_attenuation`. Set `spot_angle` in degrees
  (0, 180] and positive `spot_angle_attenuation`. Defaults are 45 and 1.

For either positional light, pass a `spatial::LocalLight3D` to
`spatial::local_light_node(light)` or `spatial::set_local_light(scene, id, light)`.
Use `range`, `attenuation` and `beam`. The default is `spatial::Beam.Omni`.
For a spot, supply `spatial::Beam.Spot { angle: 30, attenuation: 2 }`.
Edits preserve the light's class. Range must be finite and nonnegative.
Zero disables the light. Radial attenuation accepts signed finite exponents.

## Distance fade

Set `distance_fade_enabled = true` on an omni or spot light to reduce
its energy with distance from the camera. Distance uses the light's
world position and includes the camera's horizontal and vertical offsets.
The fade starts at `distance_fade_begin` (default 40) and follows a
smoothstep curve over `distance_fade_length` (default 10). A nonpositive
length cuts the light off immediately past the start. Directional
lights ignore these settings.

In Honk, set `LocalLight3D.fade` to a `spatial::DistanceFade` with
`enabled`, `begin` and `length`. The `shadow` field retains
`distance_fade_shadow` (default 50) for scenes with shadows disabled.
Use finite values. Mesh selection uses full energy even beyond the
fade. At the endpoint the light can occupy a view slot with zero
energy. Beyond it the view slot is free.

## Render layers

Set `layers` on MeshInstance3D and light nodes. Each defaults to 1.
The active Camera3D sees a mesh or light if its `cull_mask` (default
`0xfffff`) shares a bit with that node's layers. A parent hidden by
the camera mask can still have visible children. Setting `visible` to
false hides the whole subtree.

Set `light_cull_mask` on a light to choose which meshes it illuminates.
The default is `0xffffffff`. A visible mesh must share a layer with
this mask. That layer need not be visible to the camera. For example,
a camera on layer 1 sees a light on layer 1 and a mesh on layers 1
and 2. The light can illuminate the mesh through layer 2 alone.

In Honk, edit `Node3D.layers` with `spatial::apply_node`. Use
`cull_mask` on the camera or either light struct with the corresponding
setter. Masks use the low 32 bits of a signed 64-bit decimal integer
in a scene file. For individual layers 1–20,
use `spatial::layer_value(mask, layer)` and
`spatial::set_layer_value(mask, layer, enabled)`. Both return false
for invalid layer numbers and leave the mask unchanged.

## Vertex transforms

Set `billboard_mode` on StandardMaterial3D or pass `spatial::VertexOptions`
in `MeshInstance3D.vertex`. The [Honk vertex shader](../../ports/godot/billboard.honk)
uses the [mesh shader capabilities](godot_mesh.md).

| Mode | `billboard` | Orientation |
| --- | --- | --- |
| 0 | `Billboard.Disabled` | Original mesh |
| 1 | `Billboard.Enabled` | Faces the camera |
| 2 | `Billboard.FixedY` | Stays upright along world Y |
| 3 | `Billboard.Particles` | Faces the camera and uses the first animation cell |

Set `billboard_keep_scale` (`keep_scale`) to retain the lengths of the
world transform's axes. Mirroring still affects face culling. Avoid
looking straight along world Y in mode 2. For mode 3 use
`particles_anim_h_frames` and `particles_anim_v_frames` (`h_frames`
and `v_frames`) from 1 through 128. MeshInstance3D has zero particle
rotation and progress. `particles_anim_loop` (`anim_loop`) is retained.
Particle simulation and animated particle data are unsupported.

Enable `fixed_size` to scale by view depth in perspective or by half
the visible height in orthogonal projection. Set `grow` and a finite
`grow_amount` to move vertices along local normals. Nonzero growth
requires a normal channel. Both options also work without billboarding.
Adjust [mesh bounds](godot_3d.md#mesh-bounds) for displaced geometry.

## Shading

For direct Honk instances, set `MeshInstance3D.shading` and
`specular_mode` explicitly. Their defaults are `Shading.Unshaded`
and `SpecularMode.Disabled`. Text StandardMaterial3D defaults to
per-pixel Burley and Schlick-GGX.

| Resource property | Number | Honk value |
|---|---|---|
| diffuse_mode | 0 | Shading.Burley |
| diffuse_mode | 1 | Shading.Lambert |
| diffuse_mode | 2 | Shading.LambertWrap |
| diffuse_mode | 3 | Shading.Toon |
| specular_mode | 0 | SpecularMode.SchlickGGX |
| specular_mode | 1 | SpecularMode.Toon |
| specular_mode | 2 | SpecularMode.Disabled |

Set `roughness`, `metallic` and `metallic_specular` in [0, 1].
Defaults are 1, 0 and 0.5. The mobile fallback for an unassigned material
uses linear gray 0.6, roughness 0.8, metallic 0.2, Lambert and Schlick-GGX.
Honk marks its tint with `albedo_is_linear`. Ordinary material colors are sRGB.
See [linear maps](godot_maps.md) for roughness, metallic and direct light
occlusion, including packed ORMMaterial3D textures. See also
[rim lighting and backlighting](godot_diffuse.md).

In text resources, enable `emission_enabled` to add normalized
sRGB `emission` with `emission_energy_multiplier` in [0, 65504].
In Honk, set `emission` and `emission_energy` directly. Without direct
or [ambient light](godot_environment.md) only emission contributes.
Unshaded surfaces ignore both.

Set `emission_texture` to an RGBA8 PNG. Its RGB uses the
[albedo sampler](godot_mesh.md#materials) and ignores alpha.
`emission_operator` combines the two linear colors by addition (0,
default) or multiplication (1) before applying energy. A missing
texture contributes black. In Honk set `MeshInstance3D.emission_map`
to a `spatial::EmissionMap` with a scene texture ID in `texture` and
`operation` set to `EmissionOperator.Add` or `EmissionOperator.Multiply`.

By default emission follows albedo UVs, including particle atlas
selection. Set `emission_on_uv2` (`on_uv2`) to use secondary UVs,
which start at zero if absent. Godot applies `uv2_scale` and
`uv2_offset` only with `detail_uv_layer = 1`. In Honk set `detail_uv2`
and supply `scale` and `offset` on the map. See also
[detail layers](godot_maps.md#detail-layers). Triplanar sampling is unsupported.

The [mesh shaders](../../ports/godot/mesh_shaders.honk) support nonuniform
scale, signed direct lighting and [screen-space roughness limiting](../../ports/godot/mesh_gradients.honk).
Highlights can shift near silhouettes. On a smooth black quad under
a faint frontal light, reducing roughness from 0.001 to 0.0001 can
turn a saturated highlight black. At roughness 0.05 the two GPUs
also disagree about the highlight boundary in Godot.

## Mobile light limits

Each view uses the first eight visible directional lights. Each mesh
can receive up to eight omni lights and eight spot lights independently.
The [local light selection](../../ports/godot/mesh_light_bounds.honk)
favors lights with closer world bounds centers, greater energy and
longer range. Below 90° a spot's bounds center is halfway along
its beam. From 90° it is at the light.
Negative lights compete on equal terms with positive ones.

Local lights need overlapping bounds and a matching receiver mask.
Touching alone is insufficient. Generated surfaces have a minimum
extent of 0.00001 per axis. Saved surfaces use their stored bounds.
A winner outside the camera mask or frustum
can occupy a slot without illuminating the mesh. The [view](../../ports/godot/mesh_lights.honk)
and each mesh have separate limits of 256 candidates per local type.
Honk considers local lights in reverse tree order. Ties, changes to
the tree, saved bounds, touching edges and very crowded scenes can
produce different selections from Godot.

## Other limits

Lit surfaces submitted for drawing return `InvalidGeometry` for
missing normals, a world transform rejected by `affine_inverse`
or a nonfinite normal matrix. The inverse checks a binary32 determinant
before applying the view. Nearly dependent axes can lose precision.
Per-vertex shading, environment reflections,
shadows, other light types and physical units are unsupported.

After `vulkan::prepare`, `spatial::color_precision(session.vendor_id)`
selects Fraction4 on GeForce and Fraction8 on Iris Xe.
Arbitrary colors, filtering, UV boundaries, coplanar ties and clipping
boundaries may differ. Positive overflow maps to black on GeForce and white on Iris Xe.
Four frontal white lights at energy 16,395 already produce that split
on white. A channel whose linear albedo rounds to binary16 zero
multiplies overflowed diffuse light to give black on both adapters.
When infinite radial attenuation meets a zero cone factor, Fraction4
skips the light and Fraction8 resolves the pixel to black on the tested scene.
Keep both attenuation and the sum of attenuated energies and emission
well below 65,504. Near overflow or cancellation, rounding
or changing the accumulation order can reverse black and white.
Interpolated normals and positions can also shift the result by several
RGB codes, particularly near a light center or a narrow cone edge.
See [mesh comparisons](godot_mesh.md#comparison) for measured differences.
