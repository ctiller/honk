# Panel and separator styles

The [scene loader](../../ports/godot/style_text.honk) resolves StyleBoxEmpty,
StyleBoxLine, StyleBoxFlat and StyleBoxTexture as subresources or external format-3 `.tres` files through
`tscn::Resources`. Use `theme_override_styles/panel` on Panel and
PanelContainer or `theme_override_styles/separator` on HSeparator and
VSeparator.

```ini
[gd_scene format=3]

[sub_resource type="StyleBoxLine" id="stroke"]
vertical = true
color = Color(0, 1, 0, 1)
thickness = 3
content_margin_left = 2.75

[node name="Box" type="PanelContainer"]
offset_right = 16.5
offset_bottom = 12
theme_override_styles/panel = SubResource("stroke")

[node name="Child" type="Control" parent="."]
```

PanelContainer fits its visible children inside the four content margins.
A negative or omitted margin uses the style's intrinsic margin. For a
vertical line this is half its thickness on the left and right and zero
elsewhere. A horizontal line reserves space above and below. In this
example the child starts at (2.75, 0) and measures 12.25 by 12.
StyleBoxEmpty has zero intrinsic margins and draws nothing.
Panel leaves child placement alone.

[Separators](canvas_controls.md#separators) keep their own minimum size.
They truncate the control and style sizes to integer pixels, then center
the style's minimum span across the separator. The line can run in either
direction. The [drawing code](../../ports/godot/panel.honk) subtracts
`grow_begin` from the starting coordinate and adds the sum of
`grow_begin` and `grow_end` to the length before truncating both results.

For a private copy call `canvas::override_style` on the control settings.
This breaks the control's link to any shared override.
Use `bind_style(scene, id, -1)` to resume [theme lookup](canvas_themes.md). Follow the
[layout steps](canvas_controls.md#containers) to apply the settings
and drain pending sorts. A panel leaving the tree retains its last
resolved padding for off-tree measurements. On reentry its children can
see the previous inner maximum before the replacement style takes effect.
A resize during entry reaches descendants before the outer container
passes down its maximum. For example, under an eight-pixel cap a hidden
panel with 2.5 pixels of horizontal padding can retain a nine-pixel
child until shown. The visible child then measures 5.5 pixels.

## Shared overrides

Each `SceneTree` has its own [style table](../../ports/godot/scene_styles.honk).
References to the same subresource or normalized external path share a
slot within that tree, including across instances of a packed child.
Equal values alone do not imply sharing. Instantiating the pack into
another tree starts from the original values. Passing a copy of a node
to `canvas::new_node` in the same tree retains its slot and reads the
current style. Use `bind_style` to change the slot on an existing node.

* Read the slot with `canvas::style_slot(scene, id)`. A result of -1 means
  there is no shared style. The slot can come from a theme or an override. Use `canvas::add_style(scene, box)` for a
  new Empty, Line, Flat or Texture slot.
* Call `canvas::bind_style(scene, id, slot)` to share it or pass -1 to
  remove the override.
* Copy `scene.styles[slot]`, edit the copy and pass it to
  `canvas::update_style(scene, slot, box)`. The kind must stay the same.
  Call `layout_controls` after edits and `flush_minimums` before reading
  sorted rectangles.

In-tree controls with direct overrides receive changes in subscription order. Rebinding even
the same slot moves a control to the end. Before a sort, a parent
notified first can still measure its child's previous minimum.
If a descendant's visibility or theme change invalidates that cache,
the parent can read the new padding before the child's own notification.
Off-tree, the last resolved style still supplies padding even if the
control has since bound a different override.

Slots live for the lifetime of the tree. [Inherited styles](canvas_themes.md)
notify controls through the theme before drawing.
`resource_local_to_scene` remains unsupported.

## StyleBoxFlat

Use `canvas::StyleBox { kind: canvas::StyleKind.Flat }` and edit its
`flat` settings. The [resource reader](../../ports/godot/style_text.honk)
accepts background, border and shadow colors, four border widths, four
corner radii, corner detail, expansion margins, skew, shadow size and
offset, border blending, center fill and antialiasing settings. Side
arrays start at the left and run clockwise. Corner arrays start at the
top left. A negative content margin falls back to that side's border
width. Expanding the drawing or adding a shadow leaves padding unchanged.

The [tessellator](../../ports/godot/flat_style.honk) scales opposing
borders and radii to fit. Inset curves share any remaining overlap in
proportion to their borders. Corners use 1 to 20 segments per quarter.
For curved or skewed boxes, antialiasing feathers the border or fill
on each side. The port assumes unit viewport oversampling. Separators
pass the style an integer rectangle while panels retain fractional sizes.

## StyleBoxTexture

Set `kind` to `canvas::StyleKind.Texture` and set `texture.texture_id`
to a texture in the same tree. Use `canvas::create_texture` to create
one or `canvas::get_texture` to reuse a sprite or textured control's
image. Pass -1 to clear the image. A null image draws nothing and
retains the same padding.

The four `texture_margin` values set the widths of the edge strips.
A negative content margin uses the corresponding strip width. Both
support fractional pixels. Set `region` to select part of the image.
For an atlas, the [drawing code](../../ports/godot/nine_patch.honk)
clips to the view before applying `expand_margin`. A zero-width or
zero-height strip inside the view stays empty. Touching the edge
counts as a miss and keeps the original rectangles. A valid source
can still draw on an expanded zero-size panel. Negative destination
sizes use their absolute extents. Negative source dimensions reverse
the corresponding corners.

Set `horizontal` and `vertical` independently to `PatchAxis.Stretch`,
`Tile` or `TileFit`. Disable `draw_center` to keep just the border.
`modulate_color` tints the whole patch. The [Honk shader](../../ports/godot/shaders.honk)
reads margins and region through the same storage capability as
[NinePatchRect](canvas_controls.md#ninepatchrect), with the same rounding
limits at sampling boundaries.

At an exact texel boundary, one binary32 step in the reciprocal of
the destination span can change the selected texel. For spans of the
form `n * 2^k`, with integer `n` from 64 through 127, the host supplies
both measured rounding profiles through read-only storage. The shader
selects one through the filter precision uniform. Other spans use
the shader's reciprocal estimate.

To measure rounding, scale boxes with odd widths from 1 to 127 to
the same odd screen width and read the middle pixel of the eight-column
grid with nearest filtering. Repeat at several scales. Compare the
selected column with multiplying the interpolated local coordinate
by the nearest binary32 reciprocal and its two neighbors. The
[profile table](../../ports/godot/nine_patch.honk) records the adjustment
in binary32 steps. The paired probes exercise all 64 entries with
fractional and integral widths at a common 15-pixel screen width.

## Comparisons

The [paired probes](../../ports/godot/style_cases.py) compare 488 frames
and 876 layout records. The [host test](../../ports/godot/style_test.honk)
also checks external resource reads, incompatible types and line vertices.

[Shared edits](../../ports/godot/shared_style_cases.py) compare another
322 frames, 1,516 layout records and 966 style records. Each style record
identifies the first current holder in the original node order and tracks
raw margins, resolved minimum size and line properties.
The [host test](../../ports/godot/shared_style_test.honk) checks path aliases,
separate instances in two trees and rejected slot and kind changes.

[Flat styles](../../ports/godot/flat_cases.py) add 409 frames, 733 layout
records and 529 pairs of identity and flat property records. The probes
compare live changes through shared resources, including edits while one
holder is detached. They also check the previous child fit before the next
sort. The [host test](../../ports/godot/style_test.honk) compares the
general tessellator with the default panel triangle by triangle and
checks all 920 corner samples against `TransformMath`.

Rotated probes exercise both a root drawn through the vertex shader
and a child transformed during traversal. The [shader probe](../../ports/godot/shader_probes.honk)
uses C99 `fmaf` to check the projected points separately from the
scene's CPU world coordinates. Both paths preserve their own rounding.

[Texture styles](../../ports/godot/texture_style_cases.py) add 736 frames,
1,018 layout records and 808 pairs of style and texture records. The traces
distinguish shared styles from distinct styles using the same texture.
The cases include all nine pairs of stretch modes, fractional margins,
atlas clipping, sampler overrides, null images and live changes to a
resource with a detached holder.
