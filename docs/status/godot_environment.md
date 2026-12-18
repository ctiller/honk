# Godot 4.7.2 flat environments

Assign an `Environment` subresource or external `.tres` to
`WorldEnvironment.environment` or `Camera3D.environment`. The active
camera's resource takes priority, even if it has no properties.
A missing or `null` assignment falls back to the current WorldEnvironment.
Without an active camera only the viewport clear color remains.
The scene retains its selected world for a camera added later.

An assigned WorldEnvironment entering or leaving the tree, or a change
of environment resource in the tree, selects the first assigned world
in tree order. Moving siblings alone keeps the current selection.
Reassigning the same resource also keeps it. A different resource with
the same colors triggers selection.

```ini
[sub_resource type="Environment" id="day"]
background_mode = 1
background_color = Color(0.25, 0.5, 0.75, 1)
ambient_light_source = 2
ambient_light_color = Color(0.75, 0.5, 0.25, 1)
ambient_light_energy = 0.5

[node name="World" type="WorldEnvironment" parent="."]
environment = SubResource("day")
```

## Background and ambient light

`background_mode` selects the viewport clear color (0, default) or
`background_color` (1). `ambient_light_source` selects the background
(0, default), no ambient light (1) or `ambient_light_color` (2).
Both color properties default to black and use normalized sRGB.

The visible background uses `background_energy_multiplier` on sRGB.
Background lighting uses the same multiplier on linear RGB. Explicit
ambient color uses `ambient_light_energy` on linear RGB independently.
Both energies default to one and accept values from zero through 65,504.
See the [precision limits](godot_lighting.md#other-limits).

For opaque per-pixel materials, ambient light depends on albedo,
nonmetallic fraction and [occlusion](godot_maps.md). It uses the full
occlusion map regardless of `ao_light_affect`. [Clearcoat](godot_clearcoat.md)
reduces ambient light except in toon diffuse mode. Set
`disable_ambient_light = true` to keep direct lighting and emission alone.
Unshaded surfaces ignore lighting. Both shaded and unshaded surfaces
support [distance and height fog](godot_fog.md). Sky resources,
environment reflections and postprocessing are unsupported.

## Honk

The graphics code is idiomatic Honk that matches Honk's specs.
Use [`spatial::Environment.Flat`](../../ports/godot/environment.honk)
with a `FlatEnvironment` or use `Environment.None`. Set `Camera3D.environment`
or pass [`spatial::world_environment(value)`](../../ports/godot/mesh_environment.honk)
to `canvas::new_node`. Change a world assignment with
`spatial::set_world_environment`. Instances retain copies of the settings
and scene-local resource IDs. Give identical flat settings distinct
`resource_id` values to distinguish them in direct Honk assignments.

`spatial::render_scene` defaults to a transparent viewport. Its clear
color is black. A custom background retains RGB at zero alpha.
For an opaque viewport pass `false` after the precision argument.
The final `clear_color` parameter defaults to sRGB gray 0.3.

Resource reads use `tscn::Resources` and rendering uses `graphics::Graphics`.
The [mesh programs](../../ports/godot/mesh_shaders.honk) use
[`gpu::Uniform` and `gpu::ReadStorage`](../design/05.6-targets-and-shaders.md)
for projection and scene data including ambient light.

## Comparison

Run the [mesh comparison](godot_mesh.md#comparison) and
`build/honkc-graphics-pipe.exe run ports/godot/environment_test.honk`.
The [host probes](../../ports/godot/environment_test.honk) passed.
Of [426 environment and material combinations](../../ports/godot/environment_cases.py),
425 matched exactly on both devices, including all 258 color ramp frames,
ten live world edits and two scenes that add a camera after loading.
On the glossy quad under ambient
and directional light, 38 pixels on Iris Xe and 25 on GeForce differed
by one grayscale level. Alpha matched throughout. These measurements
apply only to the comparison scenes.
