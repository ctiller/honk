# Panel and separator styles

The [scene loader](../../ports/godot/style_text.honk) resolves StyleBoxEmpty
and StyleBoxLine as subresources or external format-3 `.tres` files through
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
Pass `canvas::StyleBox {}` to restore the default. Follow the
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
  there is no shared override. Use `canvas::add_style(scene, box)` for a
  new Empty or Line slot.
* Call `canvas::bind_style(scene, id, slot)` to share it or pass -1 to
  remove the override.
* Copy `scene.styles[slot]`, edit the copy and pass it to
  `canvas::update_style(scene, slot, box)`. The kind must stay the same.
  Call `layout_controls` after edits and `flush_minimums` before reading
  sorted rectangles.

In-tree users receive changes in subscription order. Rebinding even
the same slot moves a control to the end. Before a sort, a parent
notified first can still measure its child's previous minimum.
If a descendant's visibility or theme change invalidates that cache,
the parent can read the new padding before the child's own notification.
Off-tree, the last resolved style still supplies padding even if the
control has since bound a different override.

Slots live for the lifetime of the tree. Inherited Theme resources,
`resource_local_to_scene` and custom StyleBoxFlat settings remain unsupported.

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
