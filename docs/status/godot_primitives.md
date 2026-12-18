# Godot 4.7.2 torus and prism meshes

Use [`spatial::add_primitive`](../../ports/godot/primitive_mesh.honk) under
`canvas::TransformMath`. It returns a scene-local mesh ID or −1 on failure.
For example, to make a torus with a lightmap UV channel, use

```honk
let ring = spatial::TorusMesh { rings: 24, ring_segments: 12 };
let shape = spatial::PrimitiveMesh.Torus { torus: ring };
let id = spatial::add_primitive(scene, shape, false, true);
```

The last three arguments are optional. They control face reversal,
UV2 generation and UV2 padding, with defaults false, false and 2.
Both shapes reject a nonfinite UV2 chart before adding the mesh.
For example, a prism with zero width and depth needs nonzero padding
to generate UV2. The [mesh limits](godot_mesh.md#surfaces) still apply.

## TorusMesh

Set distinct finite `inner_radius` and `outer_radius` values, initially
0.5 and 1. The smaller radius determines the inner edge even when
the fields are reversed. Signed radii are supported.

`rings` counts steps around the center and `ring_segments` counts steps
around the tube. They default to 64 and 32. Both need at least three
steps. The [text loader](../../ports/godot/mesh_text.honk) keeps the last
value on an assignment below three, as Godot does after reporting an
error. Honk does not log that diagnostic. Direct creation rejects an
invalid count. The grid repeats both seams for UVs, giving
`(rings + 1) * (ring_segments + 1)` vertices.

## PrismMesh

Use `spatial::PrimitiveMesh.Prism { prism: spatial::PrismMesh {} }` for
a unit prism. Set `size` and move the ridge with `left_to_right`, initially
0.5. Zero places it above the left edge and one above the right.
Values outside this interval extend the ridge beyond the base.

Set `width`, `height` and `depth` on the Honk struct for extra subdivisions.
In text scenes use `subdivide_width`, `subdivide_height` and
`subdivide_depth`. Each defaults to zero. Negative text assignments
reset the count to zero. Direct counts must be nonnegative.

## Comparison

Run `build/honkc-graphics-pipe.exe run ports/godot/primitive_test.honk`
and the [mesh fingerprinter](godot_mesh.md#comparison).
The [120 cases](../../ports/godot/primitive_cases.py) require exact
pixels and surface arrays, including indices, normals, tangents, UVs
and optional UV2. They check reversed radii, flipped faces with reversed
culling, off-center ridges and unequal subdivisions.

The graphics code is idiomatic Honk that matches Honk's specs.
Resource I/O uses `tscn::Resources`. Both shapes use the existing
[mesh shaders](../../ports/godot/mesh_shaders.honk) through
`gpu::Uniform` and `gpu::ReadStorage`, with drawing via `graphics::Graphics`.
