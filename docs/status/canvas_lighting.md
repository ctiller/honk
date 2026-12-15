# Canvas lighting

The [canvas port](godot.md) implements diffuse and specular lighting from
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
No shadows or custom light functions.
The loader rejects enabled shadows.

## DirectionalLight2D

The viewport selects up to eight enabled, visible directional lights before
layer filtering. Only mapped receivers respond to direction and height.
Shadow distance, Z range and item cull mask do not affect this path.

The [Honk fragment program](../../ports/godot/shaders.honk) gets the light
table offset and world modes via `U::get()`. Each CanvasLayer carries its
own modes in the transform's spare third origin component. Two bits per
light encode skip, add, subtract or mix. `S::slice()` supplies layer data
and one color per selected light, with energy folded into alpha.
Frames with normal maps add a parallel table of directions and heights.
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

## CanvasTexture normal maps

Set `normal_texture` to an image or use `canvas::set_canvas_normal`
with the wrapper and image handles. Pass −1 to clear it. Changing the
channel invalidates cached samplers for that wrapper, including shared
views. A normal or specular AtlasTexture keeps its own handle while
sampling the entire underlying image. Both channels use the diffuse
UV, filter and repeat settings. They cannot bind a CanvasTexture.
A CanvasTexture wrapping another via an atlas gets a 1×1 white diffuse
fallback. Its pixel-space source rectangles use that extent for normal
UVs while opacity queries still address the underlying image.

[Packing](../../ports/godot/normal_map.honk) shares image storage across
channels. Bit 31 of the vertex point-list address selects a four-row
descriptor instead. It contains the normal image, model and canvas bases,
canvas origin and addresses of the point list and directional vectors.
Flat frames keep the original light tables and 72-byte vertex layout.

The [fragment math](../../ports/godot/normal_math.honk) decodes red
and inverted green, reconstructs positive Z, applies rectangle flips
and transforms XY by the normalized columns of each basis in turn.
Diffuse RGB scales by the nonnegative dot of unit normal and light vectors.
Directional height interpolates from the negative global Y axis toward
positive Z before normalization. Point height scales by mean canvas
axis length. Texture offset moves the light image independently of the
light position.

Normal map coverage includes 176 frames in 18 paired streams across
Sprite2D, TextureRect, Polygon2D and flat controls. Outside this corpus
two consecutive frames on RTX gave red 110 where Godot gave 109 at one
pixel.

## CanvasTexture specular highlights

Godot mobile uses Blinn highlights when a receiver has a normal map
and `specular_shininess` is below 0.999. Its default of 1 disables them,
even with a `specular_texture`. A missing specular image samples white.
The RGB channels tint the reflection independently of diffuse color.
Texture alpha scales shininess. The alpha of `specular_color` is ignored.

Read and edit `canvas::Specular` with `get_canvas_specular` and
`set_canvas_specular`. Image handles follow the normal channel rules.
Color and shininess edits preserve cached samplers. The
[Honk shader](../../ports/godot/specular_math.honk) supports RGBA8
maps. High shininess can amplify device rounding differences.

At zero height a point light has no direction at its exact center.
Mapped receivers get no highlight there.

Specular coverage includes 159 frames in 16 paired streams and 609
channel observations.
