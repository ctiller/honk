# Canvas lighting

The [canvas port](godot.md) implements the flat diffuse path from
Godot 4.7.2 mobile. [Scene loading](../../ports/godot/scene_text.honk)
and [live edits](../../ports/godot/directional.honk) support color, energy,
add, subtract, mix, enablement, editor-only exclusion and inclusive layer ranges.
Use `canvas::set_directional_light` or `canvas::set_point_light` with a scene, node ID and settings.

Visibility follows the light's ancestors to the canvas boundary.
Sibling moves keep registration order. On exit the last entry of that type fills the gap.
Re-entry appends. This models lights registered on one source canvas.
Contributions can reach other layers. Ordering and limits with lights
registered on several source canvases can differ from Godot.

Diffuse uses the sampled and tinted color before CanvasModulate.
Normal materials start with the modulated color. Unshaded bypasses both
modulation and lighting. Light-only starts with the original RGB and
scales alpha by summed light alpha, retaining RGB even without lights.
No shadows, normal maps, specular or custom light functions.
The loader rejects enabled shadows.

## DirectionalLight2D

The viewport selects up to eight enabled, visible directional lights before
layer filtering. Height, direction, shadow distance, Z range and item cull
mask do not affect this path.

The [Honk fragment program](../../ports/godot/shaders.honk) gets the light
table offset and world modes via `U::get()`. Each CanvasLayer carries its
own modes in the transform's spare third origin component. Two bits per
light encode skip, add, subtract or mix. `S::slice()` supplies layer data
and one RGBA row per selected light, with energy folded into light alpha.
Both stages bind these capabilities to push constants and read-only storage.
[Host probes](../../ports/godot/shader_probes.honk) run the same programs
with injected values.

[Eight paired command streams](../../ports/godot/lighting_cases.py)
compare 86 frames including live edits, layer changes, reparenting,
light order and a ninth light. These exercise exact byte comparisons
with dyadic light values. Rounding with other inputs can differ.

## PointLight2D

[Point lights](../../ports/godot/point_light.honk) project a texture
through its scale and offset, the light's global transform and its canvas
view. A missing texture contributes nothing. Change or clear the image
with `canvas::set_texture`. The frame shares source pixels with other draws.

After viewport and layer filtering, point lights fill the remaining slots
in the 256-light canvas array. Each item selects up to 15 by mask, final Z
and screen bounds. Its vertex program passes the list address and viewport
position to the fragment program. The latter reads the inverse transforms,
colors, modes and images through `S::slice()`. Point lights blend after
directional lights. Light alpha and energy scale RGB. Texture alpha controls
blending and contributes to light-only coverage, even at zero energy.

The receiving draw selects nearest or linear filtering. The shader models
the decal atlas's transparent border and approximates its coordinate rounding
with a 16-pixel inset. It does not reproduce atlas packing or eviction.
Use ordinary RGBA8 images. HDR conversion, texture wrappers, transform
rounding and atlas placement can give different results.

Seventeen paired streams compare 177 frames with shared textures, alpha,
filtering, overlapping lights, item and layer selection, camera motion,
reparenting and a sixteenth light. A [component test](../../ports/godot/resource_cases.honk)
checks slot sharing with a directional light at the canvas limit.
