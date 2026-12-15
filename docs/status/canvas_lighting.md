# DirectionalLight2D

The [canvas port](godot.md) implements the flat diffuse path from
Godot 4.7.2 mobile. [Scene loading](../../ports/godot/scene_text.honk)
and [live edits](../../ports/godot/directional.honk) support color, energy,
add, subtract, mix, enablement, editor-only exclusion and inclusive layer ranges.
Use `canvas::set_directional_light` with a scene, node ID and settings.

The viewport selects up to eight enabled, visible lights before layer filtering.
Visibility follows the light's ancestors to the canvas boundary.
Sibling moves keep registration order. On exit the last entry fills the gap.
Re-entry appends. This models lights registered on one source canvas.
Contributions can reach other layers. Ordering and limits with lights
registered on several source canvases can differ from Godot.

The [Honk fragment program](../../ports/godot/shaders.honk) gets the light
table offset and world modes via `U::get()`. Each CanvasLayer carries its
own modes in the transform's spare third origin component. Two bits per
light encode skip, add, subtract or mix. `S::slice()` supplies layer data
and one RGBA row per selected light, with energy folded into light alpha.
Both stages bind these capabilities to push constants and read-only storage.
[Host probes](../../ports/godot/shader_probes.honk) run the same programs
with injected values.

Diffuse uses the sampled and tinted color before CanvasModulate.
Normal materials start with the modulated color. Unshaded bypasses both
modulation and lighting. Light-only starts with the original RGB and
scales alpha by summed light alpha, retaining RGB even without lights.
Height, direction, shadow distance, Z range and item cull mask do not
affect this path. No shadows, normal maps, specular, custom light
functions or point lights. The loader rejects enabled shadows.

[Eight paired command streams](../../ports/godot/lighting_cases.py)
compare 86 frames including live edits, layer changes, reparenting,
light order and a ninth light. These exercise exact byte comparisons
with dyadic light values. Rounding with other inputs can differ.
