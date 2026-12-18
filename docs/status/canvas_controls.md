# Canvas controls

[Canvas port](godot.md) · [Paired checks](../../ports/godot/README.md#checks)

## Layout

Controls support anchors, offsets, 16 presets, growth directions, size limits,
pixel and proportional pivots and inherited or explicit LTR/RTL layout. Roots and CanvasLayer children
anchor to the viewport. Others use the parent Control's size or zero.
Direction follows the nearest Control ancestor across both boundaries.
Rendering snaps control origins independently of logical transforms.
During scroll ticks, pivot, rotation and scale edits notify descendant
cameras without position smoothing. In-tree position and size changes
within Godot's equality tolerance update the rectangle without notifying
cameras or resizing children.
Showing a control refreshes layout. `global_transform` and `with_canvas`
cache unsnapped transforms in the mutable scene. In-tree notifications
invalidate descendants up to layer boundaries, exit and entry the whole subtree.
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
Overlap below half a pixel on either axis culls the item.
Repeated controls use whole-grid bounds. Before the repeat source in Y
order, culling uses the last successfully rendered basis, initially identity.
CanvasLayer resets clipping. Flattened Y-sort members use the group clip,
which the owner intersects again on its second visit. Scissors rounded
outside the viewport leave the canvas's previous scissor active.
Drawings missing the viewport cannot change it. Border contact counts.

## Containers

[CenterContainer and MarginContainer](../../ports/godot/container_layout.honk)
fit visible direct Control children. CenterContainer centers their bounded
minimum sizes, rounding down. With `use_top_left` the center is the local
origin and children contribute no minimum. MarginContainer accepts signed
`theme_override_constants/margin_*` values for left, top, right and bottom.
Non-filling children take their desired size within the available span
and their bounds. Size flags align them at the start, center or end.
Horizontal alignment follows the container's direction. Containers propagate maximum
sizes by default. Set `propagate_maximum_size` to override the default.
At initial entry, children see the outer maximum before theme margins
apply. A live margin change moves children but leaves their inherited
limit in place until another maximum update. Hidden controls can keep
their old rectangles until shown or notified of a parent resize.

[BoxContainer, HBoxContainer and VBoxContainer](../../ports/godot/box_layout.honk)
place children in a row or column. The default gap is four pixels.
Rows reverse placement in right-to-left layouts. Expanding children share
space by `size_flags_stretch_ratio`. A child reaching a bound keeps that
size while the others divide the remainder. With maximum propagation,
each child first sees the full limit and then the remaining space in
placement order. [Deferred reads](../../ports/godot/layout_queue.honk)
compare the latest sizes with the last reported values.

[AspectRatioContainer](../../ports/godot/container_layout.honk) accepts
positive ratios. Its default is a centered square fitted inside the
parent area. Width or height can determine scale, or the child can
fit inside or cover the area. Each axis then grows to at least the
child's bounded minimum, even if that changes the ratio. Horizontal
alignment mirrors in right-to-left layouts. Proportional fit modes on
TextureRect contribute to the minimum but skip fitting. Changes to
`aspect_ratio`, `aspect_mode` and `aspect_alignment` queue a deferred sort.

[GridContainer](../../ports/godot/grid_layout.honk) fills rows in child
order, skipping hidden children and reversing columns in right-to-left
layouts. Each column or row takes the largest of its children's bounded
minimums, truncated to pixels. Expanding tracks share space equally
regardless of stretch ratio. Minimums take priority, then maximums.
Unused columns share spare width without adding gaps. A row capped at
its maximum advances by its minimum, even when that overlaps the next row.
The full assigned height counts against the inherited limit.

Set `columns` to a positive 32-bit integer. Changes take effect at the
deferred sort. Horizontal and vertical gaps default to four pixels.
Use `theme_override_constants/h_separation` and `v_separation` in scenes
or `override_grid_gap` with axis 0 or 1 for live theme assignments.

[FlowContainer, HFlowContainer and VFlowContainer](../../ports/godot/flow_layout.honk)
wrap visible children into rows or columns at the available width or height.
Expanding children share each line's spare pixels by stretch ratio up to
their maximums. Use `alignment` for each line and `last_wrap_alignment`
(`Control.last_wrap`) for a short final line relative to the preceding
one. `reverse_fill` reverses line order. Mirroring uses the scaled
rectangle. Wrapping uses the local size. Use `override_grid_gap` for
spacing and `set_flow_vertical` for FlowContainer orientation.
Visible flows sort during `layout_controls` after alignment, orientation
or reverse fill edits. Read `flow_lines` for the line count and `flow_first`
for the child count on the first line. Multiline flows use the current
TextureRect size for fit expand modes.

Call `apply_control` then `layout_controls`. Even repeated `override_margin`
or `override_separation` assignments queue a sort. Box alignment and
`set_box_vertical` sort during layout. Stretch edits wait for
`flush_minimums`. Call it before reading sorted rectangles.
`render_scene` calls it. Immutable snapshots cannot. Sorting resets child anchors,
rotation and scale. Sub-tolerance resizes may preserve a drawing until redraw.
No general themes or recursive TextureRect fit negotiation.

## Separators

By default HSeparator and VSeparator draw a gray one-pixel line at the
truncated midpoint, extending one pixel past both integer ends unless
clipped. Minimum length is three pixels. The cross-axis minimum defaults
to four. Set `theme_override_constants/separation` in scenes or call
`override_separation` before `apply_control`. Detached size setters use
the default until first entry and the cached minimum after removal.
Off-tree theme changes apply on entry.

## ReferenceRect

Set `editor_only=false` for a centered red one-pixel border. Edit
`border_color` and `border_width` live. Widths clamp at zero. Reaching
either dimension fills the outer rectangle.

## Panels

[Panel and PanelContainer](../../ports/godot/panel.honk) draw the default
translucent StyleBoxFlat. Three-pixel corners shrink to fit short sides.
Two contours feather the edge by one pixel. PanelContainer fits
visible children to the margins. Panel leaves children in place. See [panel and separator overrides](canvas_styles.md).

## TextureRect

TextureRect supports seven stretch modes, six expand modes and flips.
`set_texture` replaces or clears images on TextureRect, NinePatchRect,
Sprite2D and PointLight2D. `render_scene` flushes deferred minimums.
Hidden TextureRects invalidate minimums on resize, texture and expand
edits. Detached controls retain a valid minimum
or cache the first read until reentry.
Atlas tiles wrap in the Honk fragment shader. As in
Godot, these tiles ignore flips without margins and nonzero margins
can distort tiling.

## NinePatchRect

[Patch panels](../../ports/godot/nine_patch.honk) support stretch, tile
and tile-fit on each axis, source regions, four margins and optional
centers. Signed 32-bit sums of opposite margins set the minimum even
without an image. Changing the region refreshes child layout.
Edit `Control.patch` with `apply_control`. AtlasTexture uses one region
lookup. The [Honk fragment shader](../../ports/godot/shaders.honk)
uses the same uniform and read-only storage capabilities as TextureRect.

Sampling approximates each device's rounding. Near a tile-fit threshold
the repeat count can differ. Nearest filtering can select the adjacent
texel or the opposite end of a repeated tile at an exact boundary.
Collapsed or reversed source spans are device dependent.

## Results

9,781 traces match across 32,651 records, including 2,879 TextureRect,
280 NinePatchRect, 2,218 container and 144 [ReferenceRect](../../ports/godot/reference_rect_cases.py) probes.
[Ancestor direction edits](../../ports/godot/direction_cases.py) queue box, grid
and flow sorts even if effective direction stays unchanged (198 frames, 594 records).

Probe | Frames | Records
---|---:|---:
[Style overrides](canvas_styles.md) | 488 | 876
Shared styles | 322 | 1,516
StyleBoxFlat | 409 | 733
[Panels](../../ports/godot/panel_cases.py) | 966 | 2,895
[Separators](../../ports/godot/separator_cases.py) | 308 (28 in boxes) | 440
[Flow](../../ports/godot/flow_cases.py) | 372 | 2,452 + 396 line counts
[Grid](../../ports/godot/grid_cases.py) | 432 | 2,628
[Aspect](../../ports/godot/aspect_cases.py) | 112 | 336
[Box](../../ports/godot/box_cases.py) | 772 | 4,072

Showing a box with an invalid minimum uses full inherited limits until sorting.
48 frames check cached ColorRect drawing after changes to
clipping, pivot, anchors, texture filtering and repeat.
