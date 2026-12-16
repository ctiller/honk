# Godot 4.7.2 mobile fog

Use a [flat environment](godot_environment.md) on the active camera or world.
For red depth fog that begins at two units and ends at four, add these
properties to the Environment resource.

```ini
fog_enabled = true
fog_mode = 1
fog_density = 0.75
fog_depth_begin = 2
fog_depth_end = 4
fog_light_color = Color(1, 0, 0, 1)
```

## Meshes

The [Honk fragment program](../../ports/godot/mesh_shaders.honk)
[mixes fog](../../ports/godot/mesh_fog.honk) into opaque materials after
lighting and emission, before mobile RGB10 conversion. This includes
unshaded surfaces. Additive and subtractive detail can push channels
above one or below zero until after the mix.
Set `disable_fog = true` on a StandardMaterial3D or
ORMMaterial3D to opt out.

* **Exponential** (default) uses one minus the exponential of negative
  distance times `fog_density`. Distance is the length of the view-space
  position, including on orthographic cameras.
* **Depth** raises a smoothstep between `fog_depth_begin` and
  `fog_depth_end` to `fog_depth_curve` and scales by density. The defaults
  are 10, 100 and 1 respectively. Setting either endpoint past the other
  moves both to the new value. A nonpositive end uses the camera far plane.
* **Height** uses the same exponential falloff on
  `(fog_height - world_y) * fog_height_density`, clamped to zero for
  negative products. The larger of height and distance opacity wins.
  Both height fields default to zero. The mobile specialization skips
  absolute densities at or below `0.0001f32`.

Density starts at 0.01. Like Godot's Environment setter, assigning
`fog_mode` resets it to 1 unless switching from depth (1) to exponential
(0), which restores 0.01. Put an explicit density after the mode.
Use finite values, nonnegative density (at most one in depth mode),
a positive curve, normalized sRGB `fog_light_color` and
`fog_light_energy` from 0 through 65,504. At maximum energy, tiny
densities amplify rounding differences. At density `1e-8` on a red
fog quad, the red channel differed by 13 levels near black.
Sun scatter, volumetric fog and sky resources remain unsupported.

## Aerial perspective

Set `fog_aerial_perspective` after `background_mode`. It defaults to
zero and accepts values through one. Like Godot, the loader resets
it to zero on every assignment of either flat background mode.
In Honk, set `spatial::Fog.aerial` directly.

On meshes, aerial perspective blends the fog color toward the
environment's radiance. Flat environments have black radiance, so
the renderer scales the shared linear fog tint by `1 - aerial`
before the fragment program reads it. Opacity stays the same.
On an opaque background, the blend instead uses the previous sky
color, before applying `fog_sky_affect`.

## Draw history

`fog_sky_affect` ranges from zero to one and defaults to one. It blends
the opaque background toward the fog color independently of distance.
With partial or zero influence, the mobile fog-only sky uses the
previous opaque fog draw's background, initially black. Transparent
draws and draws without fog leave this history alone. The measured
blend order is `sky + (fog - sky) * affect`. With a very bright sky,
subtraction can lose the fog color even at full influence.

The graphics code is idiomatic Honk that matches Honk's specs.
For direct calls set [`spatial::FlatEnvironment.fog`](../../ports/godot/environment.honk).
[Render the scene](../../ports/godot/mesh_render.honk) with
`spatial::render_scene` for per-tree history. To share history across
scene replacements, pass one `spatial::RenderState` as the first argument
of `spatial::render_view`, followed by the same arguments.
Only successful draws advance the state.

File access and rendering go through `tscn::Resources` and
`graphics::Graphics`. The [§5.6 capabilities](../design/05.6-targets-and-shaders.md)
carry projection via `gpu::Uniform` and the fog parameters and camera
height transform via `gpu::ReadStorage`. The [host test](../../ports/godot/fog_test.honk)
runs those programs with host handlers and simulates a failed draw.

## Comparison

Run `build/honkc-graphics-pipe.exe run ports/godot/fog_test.honk` and the
[mesh fingerprinter](godot_mesh.md#comparison).
The [373 fog scenes](../../ports/godot/fog_cases.py) require byte-exact
RGBA8 and geometry traces. The comparison includes camera overrides,
rotated height fog, material opt-outs, emission above one, unshaded
detail and 181 aerial perspective cases covering property order,
transparent and opaque viewports, sky history and near-white channels
that round up to RGB10 code 512.
