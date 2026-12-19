# Control themes

[Loading](../../ports/godot/theme_text.honk) accepts a format-3 Theme as
a subresource or an external `.tres` through `tscn::Resources`. References
to the same resource share a slot within a scene. Each instance of the
whole scene gets a fresh table.

```ini
[gd_scene format=3]

[sub_resource type="StyleBoxEmpty" id="inset"]
content_margin_left = 3

[sub_resource type="Theme" id="ui"]
PanelContainer/styles/panel = SubResource("inset")
Compact/base_type = &"HBoxContainer"
Compact/constants/separation = 1

[node name="Shell" type="PanelContainer"]
offset_right = 32
offset_bottom = 16
theme = SubResource("ui")

[node name="Row" type="HBoxContainer" parent="."]
theme_type_variation = &"Compact"
```

Here Shell leaves three pixels of padding on the left. Row inherits
the theme and leaves one pixel between adjacent visible controls.

## Lookup

Each item resolves independently. A local override wins even when equal
to the default. Search the control's theme and then those on successive
Control parents. A non-Control parent ends the search. A missing item
falls through to the next owner and ultimately the built-in default.

The nearest theme declaring the requested variation supplies its chain
of base types. Within **each** theme try that chain first, then the node
class and its native ancestors. For example, a nearer `Control` value
beats a farther `Compact` value. Undeclared variations leave the class
lookup intact. Cyclic base declarations fail to load.

| Controls | Supported items |
| --- | --- |
| Panel and PanelContainer | `styles/panel` |
| HSeparator and VSeparator | `styles/separator`, `constants/separation` |
| Box containers | `constants/separation` |
| Grid and flow containers | `constants/h_separation`, `constants/v_separation` |
| MarginContainer | `constants/margin_left`, `margin_top`, `margin_right`, `margin_bottom` |

Other Theme item families, project themes, theme scale and window
inheritance are outside this port.

## Edits

Use [`canvas::local_theme`](../../ports/godot/theme.honk) to read the
assigned slot or `add_theme` to create an empty one. Pass the slot to
`bind_theme`, or pass -1 to remove the assignment. Use `set_variation`
with a type name or an empty string. These changes refresh attached
controls immediately. Reparenting resolves items on tree entry.

Off-tree assignments change the slot and subscription immediately.
Cached styles and constants survive until reentry. A local override
takes precedence even off-tree. Clearing a style override exposes
the cached style, or looks it up if the override had prevented
that lookup. This leaves the cached constants intact.

`update_theme` takes a slot, type name, `ThemeKey` and a signed constant
or [style slot](canvas_styles.md#shared-overrides). For a style, -1
restores fallback. Base declarations come from the resource file.
A shared resource edit leaves cached items visible to an immediate
layout query. Call `layout_controls` after edits and `flush_minimums`
before reading sorted rectangles. The latter delivers pending changes
and sorts children before drawing. `render_scene` calls it automatically.
Editing a StyleBox itself can affect both direct and inherited users.
A direct override receives the notification immediately. The same style
inherited through a Theme sends its notification before drawing.

A shared Theme notifies its owners in subscription order. Assigning
the same Theme again or reentering the tree preserves that order.
Clearing the assignment and rebinding moves the owner to the end.
A child subscribed before a hidden VBoxContainer can therefore update
its minimum before the box measures it. In the paired case the box
measures 6 by 9 pixels. If the box subscribed first it stays at 4 by 6
until shown.

Within one notification the parent measures first. When removing
a theme from a PanelContainer, a child MarginContainer can already
report zero left margin while the panel still measures 11 pixels.
After sorting the panel measures four pixels, the width of the
grandchild. The old margin contributed the other seven pixels.

[Paired cases](../../ports/godot/theme_cases.py) and
[nested containers](../../ports/godot/nested_theme_cases.py) cover
154 scenes and 2,105 frames. They compare exact pixels and 11,827 control layouts with
matching records of assigned theme identity, resolved style identity,
style overrides and effective constants. A separate check follows
the resource owners and tests the second panel's color on the frame
of the edit. [Host tests](../../ports/godot/theme_test.honk) exercise
normalized external paths, rejected references and independent instances.
