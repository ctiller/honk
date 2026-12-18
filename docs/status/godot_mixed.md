# Godot 4.7.2 mixed canvas trees

A CanvasItem inherits its transform from its immediate CanvasItem
parent. Put a plain `Node`, a `WorldEnvironment` or a `Node3D` between
two Node2Ds and the inner Node2D starts a new canvas root.

```ini
[gd_scene format=3]

[node name="Outer" type="Node2D"]
position = Vector2(130, 0)

[node name="Group" type="Node" parent="."]

[node name="Inner" type="Node2D" parent="Group"]
position = Vector2(7, 5)
```

Here `Inner` has global position (7, 5). Hiding `Outer` leaves
`Inner` visible. Reparenting `Inner` directly under `Outer` without
preserving its global transform moves it to (137, 5).

The nearest CanvasLayer still supplies the canvas transform across
these nodes. Its visibility propagates only through direct CanvasItem
children. Controls directly below a non-CanvasItem anchor to the viewport.
The loader accepts plain Node declarations without properties.
Scripts and custom node types remain unsupported.

The graphics code is idiomatic Honk that matches Honk's specs.
Use `canvas::new_node` with `canvas::Node2D { effect: canvas::CanvasEffect.Node }`
for a plain Node. [World queries](../../ports/godot/world.honk)
and [drawing](../../ports/godot/scene_draw.honk) use the same
`canvas::is_canvas_item` test. Resource reads use `tscn::Resources`.
Rendering uses `graphics::Graphics` and the existing [Honk canvas
shaders](../../ports/godot/shaders.honk) with `gpu::Uniform` and
`gpu::ReadStorage`.

Run `build/honkc-graphics-pipe.exe run ports/godot/mixed_test.honk`
for the [host probe](../../ports/godot/mixed_test.honk). The
[canvas comparison](godot.md) includes [14 mixed scenes](../../ports/godot/mixed_cases.py)
with 140 frames. They cover camera motion, layer offsets, inherited
visibility and tint, clipping, Z order, lighting, material selection,
anchors, reparenting and detached children. Each frame compares
four world and screen points and the entire 32×32 RGBA8 image.
