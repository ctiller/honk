# Godot in Honk

[Canvas status](../../docs/status/godot.md) and [3D scene status](../../docs/status/godot_3d.md)
list supported features, comparison results and limits.

## Scene and drawing code

* [SceneTree](scene.honk), [live names and paths](scene_names.honk),
  [Node2D](node_2d.honk), [world transforms](world.honk),
  [recorded drawings](scene_draw.honk) and [frame traversal](tree.honk)
* [Node3D](node_3d.honk), [Transform3D and Basis](transform_3d.honk), [Euler angles](euler.honk),
  [3D scene properties](spatial_text.honk) and [world transforms and edits](spatial_tree.honk)
* [Camera3D projections, frusta and picking rays](camera_3d.honk)
* [Camera3D selection](camera_selection.honk) and [viewport registration order](viewport_nodes.honk)
* [Flat environments](../../docs/status/godot_environment.md), [selection and lighting](mesh_environment.honk),
  [host probes](environment_test.honk) and [comparisons](environment_cases.py)
* [3D render layers](../../docs/status/godot_lighting.md#render-layers),
  [light pairing](mesh_light_bounds.honk) and [layer comparisons](layer_cases.py)
* [Mobile light limits](../../docs/status/godot_lighting.md#mobile-light-limits),
  [light collection](mesh_lights.honk) and [selection comparisons](budget_cases.py)
* [MeshInstance3D and 3D lighting](mesh_render.honk), [Honk mesh shaders](mesh_shaders.honk),
  [normal gradients](mesh_gradients.honk), [3D light and material settings](../../docs/status/godot_lighting.md),
  [texture sampling](texture_sampling.honk)
  and [host capability probes](mesh_3d_test.honk)
* [Billboard, fixed size and growth](billboard.honk),
  [host shader checks](billboard_test.honk) and [render comparisons](billboard_cases.py)
* [Emission maps](../../docs/status/godot_lighting.md#shading),
  [host sampling checks](emission_test.honk) and [emission comparisons](emission_cases.py)
* [Roughness, metallic and occlusion maps](../../docs/status/godot_maps.md),
  [texture storage](mesh_textures.honk), [mesh sampling](mesh_sampling.honk),
  [host map checks](map_test.honk) and [map comparisons](map_cases.py)
* [Tangent-space normal maps](mesh_normals.honk), [host shader checks](normal_test.honk)
  and [normal map comparisons](normal_cases.py)
* [Detail layers](mesh_detail.honk), [host shader checks](detail_test.honk)
  and [detail comparisons](detail_cases.py)
* [Rim lighting and backlighting](../../docs/status/godot_diffuse.md),
  [shader math](mesh_diffuse.honk), [host checks](diffuse_test.honk)
  and [comparisons](diffuse_cases.py)
* [Clearcoat](../../docs/status/godot_clearcoat.md), [shader math](mesh_clearcoat.honk),
  [host checks](clearcoat_test.honk) and [comparisons](clearcoat_cases.py)
* [Primitive geometry](primitive_mesh.honk), [mesh and material loading](mesh_text.honk)
  and [resource tests](primitive_test.honk)
* [Surface arrays and direction packing](mesh_attributes.honk), [mesh compression](mesh_compression.honk)
  and [lightmap UVs](lightmap_uv.honk)
* [ArrayMesh loader](array_mesh_text.honk), [Godot resource writer](save_mesh_cases.gd)
  and [saved mesh cases](saved_cases.py)
* [Parallax2D scrolling and repeat grids](parallax.honk) and [camera notifications](scroll.honk)
* [Polygon2D meshes](polygon.honk), [triangulation](triangulate.honk), [polygon loader](polygon_text.honk),
  [live edits](scene_polygon.honk) and [property traces](polygon_trace.honk)
* [Line2D strokes, caps and joins](line.honk), [live edits](scene_line.honk),
  [stroke traces](line_trace.honk), [mesh storage](mesh_pool.honk) and [mesh comparisons](mesh_cases.py)
* [Shared gradient and curve edits](scene_resources.honk), [control points](curve_edit.honk)
  and [resource traces](resource_trace.honk)
* [Gradient textures](gradient_texture.honk) and [texture generation during loading](gradient_texture_text.honk)
* [Curve sampling and baking](curve.honk) and [width curve loader](curve_text.honk)
* [Gradient sampling and color math](gradient.honk), [stop ordering](gradient_sort.honk)
  and [gradient loader](gradient_text.honk)
* [CanvasLayer transforms and viewport following](canvas_layer.honk)
* [DirectionalLight2D](directional.honk), [PointLight2D](point_light.honk), [canvas shaders](shaders.honk),
  [channel packing](normal_map.honk), [normal math](normal_math.honk), [Blinn highlights](specular_math.honk),
  [lighting comparisons](lighting_cases.py) and [scope](../../docs/status/canvas_lighting.md)
* [Control and ColorRect](control.honk), [layout](control_layout.honk), [property loader](control_text.honk),
  [clipping](clipping.honk), [layout traces](control_trace.honk) and [UI comparisons](control_cases.py)
* [Container layout](container_layout.honk), [tests](container_test.honk), [cases](container_cases.py)
* [AspectRatioContainer tests](aspect_test.honk), [cases](aspect_cases.py)
* [Box layout](box_layout.honk), [size notifications](layout_queue.honk), [tests](box_test.honk), [cases](box_cases.py)
* [TextureRect](texture_rect.honk), [live texture changes](scene_texture.honk),
  [replacement cases](texture_cases.py) and [atlas tile sampling](shaders.honk)
* [NinePatchRect](nine_patch.honk), [panel comparisons](texture_cases.py)
  and [status](../../docs/status/canvas_controls.md)
* [CanvasItemMaterial examples](fixtures/material) and [Vulkan blend pipelines](../../stdlib/std/graphics/vulkan/pipeline.honk)
* [Camera2D view, limits and snapping](camera.honk)
* [Transform math capability and host handler](transform_math.honk)
* [AnimatedSprite2D playback](animation.honk) and [SpriteFrames loader](sprite_frames_text.honk)
* [AtlasTexture regions](atlas.honk) and [texture reference loader](texture_text.honk)
* [CanvasTexture and item samplers](scene_sampler.honk), [sampler traces](sampling_trace.honk)
  and [comparisons](sampling_cases.py)
* [PackedScene](packed_scene.honk), [resource effect](resource_loader.honk), [external resource tests](resource_cases.honk),
  [resource names](resource_names.honk), [scalar conversions](resource_scalar.honk), [named scenes](fixtures/named),
  [scene properties](scene_text.honk) and [variant parser](variant_text.honk)
* [PNG textures](png.honk), [Sprite2D](sprite.honk), [bounds and opacity](sprite_query.honk),
  [sprite comparisons](sprite_cases.py) and [canvas commands](canvas.honk)
* [Honk shader programs](shaders.honk), [host probes](shader_probes.honk) and [shader status](../../docs/status/shaders.md)

## Checks

Run from the repository root on Windows x64. Use the official Godot
4.7.2 stable console executable, a Vulkan graphics session with validation
layers and `spirv-val` on PATH. Put a [self-hosted compiler](../../honkc/README.md)
at `build/honkc-graphics-pipe.exe`. The mesh comparison used the working tree's
standard library and `honkc` with SHA-256 prefix `811dc729a4b24d34`.

```powershell
foreach ($test in 'tree','scene','png','loader','container','aspect','box','gradient','curve','spatial','name','camera_3d','projection','selection','mesh_3d','primitive','billboard','emission','map','normal','detail','diffuse','clearcoat','environment') {
    build/honkc-graphics-pipe.exe run "ports/godot/${test}_test.honk"
}
py ports/godot/fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
py ports/godot/spatial_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
py ports/godot/name_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
py ports/godot/camera_3d_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
py ports/godot/selection_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
py ports/godot/mesh_3d_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe
```

The [fingerprinter](fingerprint.py) runs [Godot](oracle.gd) and
[Honk](fingerprint.honk) on the same command stream and [scene files](fixtures).
See [trace records](trace_records.py) for the variable-length data.
Pass `--opt 1` or `--device 0` to narrow the default matrix.

The [headless 3D comparison](spatial_fingerprint.py) runs [Godot](spatial_oracle.gd)
and [Honk](spatial_fingerprint.honk) on the same [packed scenes](fixtures/spatial).
It requires no GPU and accepts `--opt`.

The [headless name comparison](name_fingerprint.py) runs [Godot](name_oracle.gd)
and [Honk](name_fingerprint.honk) on packed trees and runtime edits. It checks
live names, path strings and the identities returned by path lookups.

The [Camera3D comparison](camera_3d_fingerprint.py) drives a headless
[Godot SubViewport](camera_3d_oracle.gd) and a [Honk scene](camera_3d_fingerprint.honk)
through the same camera edits, resizes and point queries.

The [selection comparison](selection_fingerprint.py) checks the active camera
and its view after each edit on [Godot](selection_oracle.gd) and
[Honk](selection_fingerprint.honk). It shares [tree trace helpers](tree_trace.honk)
with the name comparison.

The [mesh comparison](mesh_3d_fingerprint.py) sends the same triangle
geometry and instance records to [Godot mobile](mesh_3d_oracle.gd) and
[Honk Vulkan](mesh_3d_fingerprint.honk) under a [camera rig](fixtures/spatial/meshes.tscn).
Honk mesh and canvas runs each allow 12 minutes per adapter.
See [mesh support and comparison results](../../docs/status/godot_mesh.md),
[ArrayMesh cases](array_cases.py), [packed cases](primitive_cases.py),
[albedo cases](albedo_cases.py), [directional](directional_cases.py) and
[positional lights](local_light_cases.py), [light limits](budget_cases.py),
[distance fades and camera walks](distance_cases.py),
[visibility parents](visibility_parent.honk) and [level of detail cases](visibility_cases.py),
[material cases](material_cases.py), [geometry traces](primitive_trace.honk)
and the [shared mesh fixture](fixtures/primitive/stage.tscn).

See the [Godot license](LICENSE.godot.txt) and [Oklab conversion license](LICENSE.ok_color.txt).
