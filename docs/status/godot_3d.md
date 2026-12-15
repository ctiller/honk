# Godot 4.7.2 spatial scenes

[Node3D](../../ports/godot/node_3d.honk) shares the canvas scene tree's IDs,
node paths and parent links. Load a format-3 `.tscn` with `tscn::load_scene`
and `tscn::instantiate` or use `spatial::create` and `canvas::add_child`.
The [loader](../../ports/godot/spatial_text.honk) accepts Transform3D,
Basis, position, rotation in radians or degrees, rotation order, scale,
quaternion, visibility and top-level state. Instances can override root
properties. Text matrices contain rows. Basis fields hold columns.

For a valid spatial ID, copy `spatial::node(scene, id)`, apply local
edits to the copy, then publish it with `spatial::apply_node`.
`read_node` resolves both the local matrix and its rotation and scale.
This read affects later rotation order changes. Use `change_rotation_order`
on the tree to respect cached components and redundant writes.

[World transforms](../../ports/godot/spatial_tree.honk) are cached.
Top-level nodes inherit visibility independently of transforms.
`set_disable_scale` takes effect when a world transform is next recomputed.
For attached nodes, use `global_transform`, `to_global`, `to_local` and the
global setters. `canvas::reparent` preserves the world transform by default.
An inverse with a zero or nonfinite determinant fails before relinking.
Use normalized axes and finite, well-conditioned transforms.

The graphics code is idiomatic Honk that matches Honk's specs.
The port reads projects through `tscn::Resources`, backed by `Fs` on disk.
`canvas::TransformMath` supplies trigonometry and square roots.
Custom handlers now need `asin`. The Windows host handler narrows
double-precision sine, cosine and arcsine results to binary32.

The [fingerprinter](../../ports/godot/spatial_fingerprint.py) compared
94 streams and 33,438 node records against headless Godot 4.7.2
(`ed1daf0bf`) on Windows x64. Edits use initial depth-first order.
Records include parent, flags, Euler order, local matrix, angles and scale.
Attached nodes add world matrix, angles, determinant and both directions
of point conversion for three probes. All bytes matched at `-O0`, `-O1`
and `-O2` with `honkc`. The SHA-256 was
`f3674e7abb7f548c8e19c40c17a928168daefe3c53343183fb146e856d77672a`.

This covers Node3D hierarchies. Mixed canvas and spatial traversal,
3D cameras, meshes, rendering, physics interpolation, callbacks and
editor gizmos remain outside this comparison. See the
[canvas renderer](godot.md) for shader and GPU coverage.
