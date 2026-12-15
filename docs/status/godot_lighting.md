# Godot 4.7.2 mobile mesh lighting

## Light nodes

The [light nodes](../../ports/godot/node_3d.honk) start with scale
disabled. Use `light_color` (normalized sRGB), `light_energy` (nonnegative, up to
65504/π) and `light_negative` to subtract a light's contribution.
The defaults are white, 1 and false.

* DirectionalLight3D shines along local −Z. Use
  `spatial::directional_node(light)` and `spatial::set_directional(scene, id, light)`.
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

## Shading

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
The [fragment shader](../../ports/godot/mesh_shaders.honk) normalizes the
interpolated normal and uses the interpolated view position to compute
distance and direction to each local light. Both stages read per-draw
data through `gpu::ReadStorage`.

For distance d and positive range r (clamped up to 0.001), the radial factor is
`max(1 − (d/r)⁴, 0)² × max(d, 0.0001)^(−attenuation)`. Inside a spot,
divide one minus the direction cosine by one minus the cone edge
cosine. Clamp that ratio to at least 0.0001 and raise it to the
reciprocal of the angle attenuation. Subtract from one to get the
cone factor. When the angle is so small that its binary32 cosine
rounds to one, Godot and Honk use the minimum ratio across the paired
mesh. The shader skips combined factors at or below 2⁻¹⁴.
It accumulates signed diffuse light in directional,
omni and spot order, multiplies by linear albedo and adds emission.

## Limits

Allow up to eight visible lights of each kind per view, excluding
zero ranges. The renderer [pairs lights](../../ports/godot/mesh_light_bounds.honk)
with each mesh using overlapping world bounds before clamping the range.
It sends the selection as a 24-bit mask in the emission row. Pairing
can differ at touching bounds or when saved bounds differ from geometry.
Godot can budget positional lights per mesh. With an active camera, exceeding
the view limit returns `InvalidGeometry`. Lit surfaces also return it for
missing normals, a world transform rejected by `affine_inverse`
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
The Fraction4 profile uses full precision for the direction in the
cone projection. Fraction8 rounds it to binary16 first. When infinite
radial attenuation meets a zero cone factor, Fraction4 skips the light
and Fraction8 resolves the pixel to black on the tested scene.
Keep both attenuation and the sum of attenuated energies and emission
well below 65,504. Near overflow or cancellation, rounding
or changing the accumulation order can reverse black and white.
Interpolated normals and positions can also shift the result by several
RGB codes, particularly near a light center or a narrow cone edge.
See [mesh comparisons](godot_mesh.md#comparison) for measured differences.
