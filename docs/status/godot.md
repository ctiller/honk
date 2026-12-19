# Godot 4.7.2 canvas

The [offscreen port](../../ports/godot/README.md) handles Node2D transforms,
[live names and node paths](godot_3d.md#names-and-paths), reparenting,
visibility, modulation, Y and Z sorting,
pixel snapping and solid geometry.
[Mixed trees](godot_mixed.md) can include plain Node, Node3D and
WorldEnvironment parents between CanvasItems.
Use `apply_sprite` for live Sprite2D grids, frames, flips, offsets and regions.
`sprite_rect` and `is_pixel_opaque` query local bounds and texture opacity.
CanvasLayer controls stacking, visibility, transforms and viewport following.
Each canvas supports one visible CanvasModulate after texture sampling.

[Control, ColorRect, TextureRect, NinePatchRect, ReferenceRect, Panel and separators](canvas_controls.md)
support layout, clipping and live edits. [Center, margin, panel, aspect ratio, box, grid and flow
containers](canvas_controls.md#containers) arrange child controls.
No general themes, locale lookup or input.

CanvasItemMaterial supports mix, add, subtract, multiply, premultiplied
alpha and disabled blending. Items can inherit a parent's material.
[DirectionalLight2D and PointLight2D](canvas_lighting.md) support diffuse and specular lighting.
No particle animation or custom ShaderMaterial.

Polygon2D supports concavity, indexed faces, internal vertices,
inversion, vertex colors and transformed UVs. Use
[`read_polygon`](../../ports/godot/scene_polygon.honk) to copy a node's
properties into a `PolygonEdit`. Change the arrays or style and call
`apply_polygon` with exclusive access to the scene. Face ends are
exclusive offsets into the index array. Invalid face ranges and
out-of-bounds indices reject the edit. Use `set_texture` to replace
or clear the image. Edited polygons rebuild their triangles at each
snapshot. No skeletal deformation or deferred redraw scheduling.

Line2D supports open and closed strips, sharp, bevel and round
joins, box and round caps, tiled or stretched textures and width
curves baked at 1–1000 samples. Use [`read_line`](../../ports/godot/scene_line.honk)
to populate a `LineEdit`. Edit the points directly or with `add_point`
and `remove_point`. Change style, texture, gradient or width curve together
with `apply_line` under `TransformMath` and `ColorMath`. It takes exclusive
scene access and caches the triangles. Use `LineEdit.texture` for texture
changes since the aspect ratio affects UVs. Resource IDs are local to the
scene, with -1 for null.
Line edits accept up to 1,048,576 points. The tessellator rejects
estimates above 1,048,576 vertices.

Curves accept `_data` and `point_N/`
fields. Explicit `point_count` stops at 65,536.
Gradients interpolate in sRGB, linear sRGB and Oklab with linear,
constant or cubic modes. GradientTexture1D and GradientTexture2D support
RGBA8 and HDR up to 8,388,608 texels. 2D fills include linear, radial,
square and conic with clamp, repeat or mirror.

Use [`read_gradient` and `read_curve`](../../ports/godot/scene_resources.honk)
with IDs from `LineEdit` or `texture_gradient`. Edit stops, interpolation,
knots or tangents, then call `apply_gradient` or `apply_curve` to rebuild
the affected strokes and gradient images under the same math capabilities.
`set_curve_resolution` rebakes samples. Visible strokes keep their meshes
until a redraw, including on reveal, tree entry or an item or inherited
sampler change. These transitions assume one edit per draw.
`render_scene` takes exclusive scene access and both math capabilities to
flush redraws. Call `flush_line_redraws` before a manual `snapshot`.
Loaded curves and `create_curve` retain knots. Curves created from samples
alone with `create_line_curve` remain read-only.

Camera2D supports both anchors, signed zoom, offset, rotation, limits and
snapping. Use `make_current` to switch and `set_camera` to edit. Disabling
or detaching the active camera selects the first enabled one in tree
order or restores identity. `current_view` returns the unsnapped view and center.
Both calls cache the active static camera's world transform and its ancestors.

For one initially current camera, `advance_camera` takes viewport size
and fixed delta per draw. It supports drag and position, rotation and
limit smoothing. Reentry resets tracking without replaying offsets.
`render_scene` calls `finish_camera` for deferred entry updates. Edit
one setting per tick with `zoom_write` for repeated zooms. No automatic
scheduling, switching during smoothing, interpolation or custom viewports.

Parallax2D supports tracking, limits, autoscroll and nested repeats.
Use `begin_scroll` and `finish_scroll` for fixed ticks under a scrolling
ancestor. Extra geometry is limited to 128 MiB per frame.

The canvas port, including containers, samplers and both shaders, is idiomatic
Honk that matches Honk's specs.
Loading uses `TransformMath` for trig and square roots,
`ColorMath` for powers and cube roots and
`ResourceNumbers` for decimal names. Host handlers use `Foreign`.
Standard `math` lacks §12.2's Math capability.

AnimatedSprite2D plays named SpriteFrames clips with relative durations,
null frames and one-shot, linear or ping-pong playback.
Set `sprite_frames` before animation, autoplay and frame.
Autoplay starts on instantiation. Nonnegative deltas advance ordered frame,
animation, loop and finish signals. No library edits or reentrant callbacks.

Sprites share PNGs, gradient textures and nested AtlasTexture views.
Nonnegative regions and margins clip at each level after flips.
UV clipping covers Sprite2D regions and AtlasTexture's `filter_clip`.
Items inherit live filtering (linear or nearest) and addressing (clamp,
repeat or mirror) independently. Defaults are linear and clamp.
CanvasTexture overrides either per draw. Each base pair keeps its first
sampler until a normal or specular image changes. Wrappers nested via
atlases draw white. No cache eviction.

One [Vulkan](graphics.md) pass per frame. Adjacent items with equal
blend and clip share an indexed draw. Both stages read 84 bytes
through `gpu::Uniform`. Layer transforms, modulation, lights
and texture pixels use `gpu::ReadStorage<f32[4]>` at set 0, binding 3.

`tscn::Resources` loads format-3 scenes, external PackedScenes and PNGs.
Gradient, Curve, GradientTexture1D/2D, AtlasTexture, CanvasTexture, SpriteFrames,
CanvasItemMaterial, StyleBoxTexture, StyleBoxFlat, StyleBoxLine and StyleBoxEmpty load inline or from `.tres`.
Tests cover `resource_name` strings, StringName, numbers, bool and null.
`Fs` reads normalized project and relative paths. Non-interlaced
8-bit PNGs support grayscale, RGB, indexed, grayscale-alpha and RGBA,
all five filters and transparency. RGBA8 uses default alpha edge repair.
Gamma values other than 45455, escaped node names, scripts, other resources,
binary formats, custom imports, general node lifecycle, mipmaps and text
are unsupported. See [3D scenes and mesh rendering](godot_3d.md).

The [fingerprinter](../../ports/godot/fingerprint.py) matches GPU names
with Godot mobile and compares four world points (local for CanvasLayer)
and exact 32×32 RGBA8 frames. 135 playback records cover clip, frame,
progress, speed, playing flag and signals at 125 ms ticks and between edits.
18,238 camera records track selection,
canvas transform, center and four screen points after scrolling,
including 598 lighting, 258 sprite edit, 120 material, 325 layer, 644 polygon, 840 gradient
texture and 1,808 line frames (420 gradient, 540 curve and 428 live edit frames).
The live line frames compare 1,156 records of points, stroke settings and
texture, gradient and width curve sharing within each snapshot.
600 further frames compare 1,532 records of stops, modes, knots, limits,
resolution and five samples per curve. With no knots Godot leaves baked
endpoints unwritten. These traces use direct sampling for empty curves
and zero stroke width between clearing and inserting. Honk bakes zeros.
284 polygon frames compare 668 records of contours, UVs, colors,
faces, texture identity within the scene and style properties.
10,517 layout traces include 243 clipping, 2,879 TextureRect, 280 NinePatchRect
and 2,218 container probes. The 33,669 records track positions, sizes, directions,
combined pivots, anchors and offsets. 120 frames cover 108 resource name queries.
224 frames compare 1,405 sprite bounds and 1,438,720 opacity queries.
553 frames compare 5,194 sampler records and 609 channel records.
856 motion samples at 125 ms include target and rotation.
1,417 frames add 2,679 parallax records of positions, offsets, repeats
and processing state. 523 frames combine controls and parallax, including
277 with a camera on a Control. [Edits](../../ports/godot/README.md#checks) use initial depth-first order.

All 18,684 frames in 2,176 scenes matched Godot 4.7.2 (ed1daf0bf) at `-O0`,
`-O1` and `-O2`. Vertex transforms approximate fused mobile operations
with compensated binary32 dot products. Rounding order and extreme
scales can change coverage near half pixels. Outside this corpus, two
successive multiply overlays on Iris Xe produced green 3 instead of 2
on some pixels. The comparison still requires exact bytes.

48 nearest grids check 49,152 clamp, repeat and mirror samples.
Ten linear grids check 10,240 mirrored tile and tinted ramp samples.
`canvas::filter_precision(session.vendor_id)` selects the empirical profile.
RTX rounds UVs down to 21 fractional bits, or 22 if either dimension exceeds
8192. Iris Xe (the default) truncates toward zero to 22. Both use eight fractional
bits per linear weight. RTX also rounds their product to eight bits
and the filtered RGBA8 sample to 16 bits per channel before tinting.
HDR filtering uses a shared exponent and compensated sums. Other devices,
UV boundaries and rounding ties can differ.

| Adapter | Frame stream SHA-256 |
| --- | --- |
| Intel Iris Xe | `3701a7a0b5d6cc2872245e1faaaa0faa323cb58b9e0ba969da657c6e2ac5771b` |
| NVIDIA RTX 4090 Laptop | `d19c91b94ae6a003f117fcad9bdef16d7b923e426fbc64e7a1a6fcb6b8798430` |
