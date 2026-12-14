# Godot 4.7.2 canvas

The [offscreen port](../../ports/godot/README.md) supports Node2D transforms,
relative node paths, reparenting, visibility, modulation, Y and Z sorting,
pixel snapping, solid geometry and Sprite2D frames and regions.
CanvasLayer controls stacking, visibility, transforms and viewport following.
Each canvas supports one visible CanvasModulate after texture sampling.

Control, ColorRect and TextureRect support anchors, offsets, the 16 anchor presets,
growth directions, minimum and maximum size, pixel and proportional pivots,
and inherited or explicit left-to-right and right-to-left layout. Roots
and children of CanvasLayer anchor to the viewport. Other controls use
the parent Control's size or zero for a non-Control CanvasItem.
Direction follows the nearest Control ancestor across both boundaries.
Rendering snaps control origins independently of logical transforms.
During scroll ticks, pivot, rotation and scale changes notify descendant
cameras without position smoothing. In the tree, position and size changes below
Godot's approximate equality tolerance update the control's rectangle
without notifying cameras or resizing children.
Showing a control refreshes its layout. `global_transform` and
`with_canvas` take a mutable scene and cache unsnapped transforms.
In-tree transform notifications invalidate descendants up to layer boundaries.
Tree exit and entry invalidate the whole subtree.
`reparent` uses `TransformMath` for camera entry between scroll ticks.
On a Control, `keep_global_transform` restores only the world origin
after entry callbacks.
Detached controls invalidate their own world cache on every move and
receive no parent transform notifications. The first `is_layout_rtl`
after exit follows the current parents. Edits reuse it until reentry.
Off-tree removal preserves cached transforms. Parenting invalidates
only the child. Preserving position under a detached parent uses the
old world origin before pivot correction.
`global_transform_const` reads without updating the cache.
Pass viewport dimensions to `instantiate`. After edits or resizing, call
`layout_controls` before querying retained transforms or updating cameras.
`clip_contents` intersects the transformed axis-aligned control bounds
with the parent clip or viewport, then rounds origin and size separately.
An intersection below half a pixel in either axis culls the item.
Repeated controls use the bounds of the whole grid. When a control
precedes its repeat source in Y order, spacing for culling uses the
last rendered basis, initially identity. `render_scene` saves the basis
after a successful draw. A CanvasLayer
starts a new clip chain. Flattened Y-sort members use the group's clip,
which the owner intersects again on its second visit. A scissor rounded
entirely outside the viewport leaves the previous scissor active on
that canvas. A drawing whose transformed bounds miss the viewport
cannot change the scissor. Touching the border counts as an intersection.
TextureRect supports the seven stretch and six expand modes, flips
and shared images. `render_scene` flushes deferred fit-mode minimums
before drawing. Hidden controls invalidate minimums on resize and expand edits.
Detached controls retain a valid minimum or cache the first read until reentry.
Edit `Control.texture` via `apply_control`. Live image replacement is unsupported.
Atlas tiles wrap in the Honk fragment shader. As in
Godot, these tiles ignore flips without margins and nonzero margins
can distort tiling. Containers, locale lookup, themes and input are unsupported.

CanvasItemMaterial supports mix, add, subtract, multiply, premultiplied
alpha and disabled blending. Items can inherit a parent's material.
Unshaded and light-only bypass CanvasModulate. With no lights, light-only
sets alpha to zero and retains RGB. Lights, particle animation and
custom ShaderMaterial resources are unsupported.

Static Polygon2D supports concavity, indexed faces, internal vertices,
inversion, vertex colors and transformed UVs. No skeletal deformation
or runtime mesh edits.

Static Line2D supports open and closed strips, sharp, bevel and round
joins, box and round caps, tiled or stretched textures and width
curves baked at 1–1000 samples. Curves accept `_data` and `point_N/`
fields. Explicit `point_count` stops at 65,536.
Gradients interpolate in sRGB, linear sRGB and Oklab with linear,
constant or cubic modes. GradientTexture1D and GradientTexture2D support
RGBA8 and HDR up to 8,388,608 texels. 2D fills include linear, radial,
square and conic with clamp, repeat or mirror.

Camera2D supports both anchors, signed zoom, offset, rotation, limits and
snapping. Use `make_current` to switch and `set_camera` to edit. Disabling
or detaching the active camera selects the first enabled one in tree
order or restores identity. `current_view` returns the unsnapped view and center.
Both `current_view` and `render_scene` take a mutable scene to cache the
active static camera's world transform and its ancestors.

For one initially current camera, `advance_camera` takes viewport size
and fixed delta per draw. It supports drag and position, rotation and
limit smoothing. Reentry resets tracking without replaying offsets.
`render_scene` calls `finish_camera` for deferred entry updates. Edit
one setting per tick with `zoom_write` for repeated zooms. No automatic
scheduling, switching during smoothing, interpolation or custom viewports.

Parallax2D supports tracking, limits, autoscroll and nested repeats.
Use `begin_scroll` and `finish_scroll` for fixed ticks under a scrolling
ancestor. Extra geometry is limited to 128 MiB per frame.

The canvas port, including TextureRect, resource loading and both shaders,
is idiomatic Honk that matches Honk's specs.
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
Items inherit filtering (linear or nearest) and addressing (clamp,
repeat or mirror) independently. Defaults are linear and clamp.

One [Vulkan](graphics.md) render pass per frame. Adjacent items with
the same blend mode and clip share an indexed draw. Both Honk shader stages read a shared
76-byte block through `gpu::Uniform`. Layer transforms, modulation
and shared texture pixels use `gpu::ReadStorage<f32[4]>` at set 0, binding 3.

`tscn::Resources` loads format-3 scenes, external PackedScenes and PNGs.
Gradient, Curve, GradientTexture1D/2D, AtlasTexture, SpriteFrames
and CanvasItemMaterial can be embedded or shared as format-3 `.tres`. Tested `resource_name`
values include strings, StringName, numbers, booleans and null.
`Fs` reads normalized project and relative paths. Non-interlaced
8-bit PNGs support grayscale, RGB, indexed, grayscale-alpha and RGBA,
all five filters and transparency. RGBA8 uses default alpha edge repair.
Gamma values other than 45455, escaped node names, scripts, other resources,
binary formats, custom imports, general node lifecycle, mipmaps, text
and 3D are unsupported.

The [fingerprinter](../../ports/godot/fingerprint.py) pairs GPUs by name
with Godot's mobile renderer and compares four world
points (local for CanvasLayer) and exact 32×32 RGBA8 frames. 135 playback
records cover clip, frame, progress, speed, playing flag and signals at
125 ms ticks and between edits. 9,498 camera records track selection,
canvas transform, center and four screen points after scrolling,
including 120 material, 325 layer, 360 polygon, 840 gradient texture and 1,380
line frames (420 gradients, 540 curves). 4,293 UI frames include 243
clipping and 2,581 TextureRect frames and 12,079 control records of positions, sizes, directions,
combined pivots, anchors and offsets. 120 frames cover 108 resource name queries.
856 motion samples at 125 ms include target and rotation.
1,417 frames add 2,679 parallax records of positions, offsets, repeats
and processing state. 523 frames combine controls and parallax, including
277 with a camera on a Control. Camera edits use initial depth-first order. See
[run instructions](../../ports/godot/README.md#checks).

All 9944 frames from 1274 scenes matched Godot 4.7.2 (ed1daf0bf) at `-O0`,
`-O1` and `-O2`. Vertex snapping approximates fused mobile operations
with compensated binary32 dot products. Rounding order and extreme
scales can change coverage near half pixels. Outside this corpus, two
successive multiply overlays on Iris Xe produced green 3 instead of 2
on some pixels. The comparison still requires exact bytes.

48 nearest grids compare 49,152 samples across clamp, repeat and mirror.
Ten linear grids check 10,240 samples on mirrored tiles and tinted ramps.
`canvas::filter_precision(session.vendor_id)` selects the empirical profile.
RTX rounds UVs down to 21 fractional bits, or 22 if either dimension exceeds
8192. Iris Xe (the default) truncates toward zero to 22. Both use eight fractional
bits per linear weight. RTX also rounds their product to eight bits
and the filtered RGBA8 sample to 16 bits per channel before tinting.
HDR filtering uses a shared exponent and compensated sums. Other devices,
UV boundaries and rounding ties can differ.

| Adapter | Frame stream SHA-256 |
| --- | --- |
| Intel Iris Xe | `df93b9fd56e3896c773d3d841ab1c0176876a9bc301986f105a99a8caf7557eb` |
| NVIDIA RTX 4090 Laptop | `b5cb6ba3ac230aef02bf6abdefd3696700001fb36389cfb7f0ec01ccb67b39ae` |
