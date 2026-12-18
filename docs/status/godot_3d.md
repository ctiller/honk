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
Custom handlers need `asin` and now take binary64 angles for `sin`
and `cos` to preserve primitive geometry. Results remain binary32.

The [fingerprinter](../../ports/godot/spatial_fingerprint.py) compared
94 streams and 33,438 node records against headless Godot 4.7.2
(`ed1daf0bf`) on Windows x64. Edits use initial depth-first order.
Records include parent, flags, Euler order, local matrix, angles and scale.
Attached nodes add world matrix, angles, determinant and both directions
of point conversion for three probes. All bytes matched at `-O0`, `-O1`
and `-O2` with `honkc`. The SHA-256 was
`f3674e7abb7f548c8e19c40c17a928168daefe3c53343183fb146e856d77672a`.

Mixed canvas and spatial traversal, physics interpolation, callbacks
and editor gizmos remain outside this comparison. See the separate
[canvas renderer](godot.md) and [mesh renderer](#mesh-rendering).

## Mesh rendering

See [surfaces, materials, shader capabilities and comparison results](godot_mesh.md).

### Mesh bounds

The camera tests the mesh bounds before the vertex shader changes
its shape. For a large [billboard](godot_lighting.md#vertex-transforms)
near the edge of the view, set `extra_cull_margin` on MeshInstance3D
to expand the bounds along each local axis. Alternatively, set
`custom_aabb = AABB(x, y, z, width, height, depth)` to replace the
local box. Six zeros restore the mesh bounds. The margin also applies
to a custom box. These bounds affect visibility ranges and local lights.
The renderer culls a box that only touches a frustum plane from outside.

With a nonzero origin and zero size and margin, Godot skips the
spatial index update. A new mesh stays out of view. A live mesh
keeps its previous bounds and draw transform until reindexed.
Each `render_scene` updates the index even without a current camera.

In Honk, use `Node3D.bounds` and `spatial::apply_node`. Set
`origin`, `size` and `margin` on `spatial::MeshBounds`. Use finite
values with nonnegative dimensions and margin.

## Visibility parents

Use a [visibility parent](../../ports/godot/visibility_parent.honk) to
switch between a distant mesh and a more detailed group. For example,
give a MeshInstance3D named `Distant` a `visibility_range_begin` of 20.
On a sibling Node3D containing the detail meshes, set
`visibility_parent = NodePath("../Distant")`. With zero margins the
detail meshes appear below 20 units and the distant mesh appears from
20 units. Distance uses the distant mesh's world bounds center. Beyond
its optional end limit both levels disappear. Both levels can draw
in the fade bands of modes 1 and 2. Mobile keeps them opaque.

The link passes down Node3D descendants, including top-level nodes.
An explicit link overrides inheritance. Chains can span multiple levels.
Camera layers and the frustum still filter each draw independently.
A masked parent still controls its dependents. A hidden or empty
parent mesh leaves them free to draw. Omni and spot lights also
follow the link. Directional lights remain global.

Use `spatial::set_visibility_parent(scene, id, path)` on attached
nodes. An empty path restores inheritance. `spatial::visibility_parent`
returns the explicit path. Renaming the target keeps the binding.
Reentering the tree resolves the path again. Use valid paths to
MeshInstance3D nodes. Instantiation and live edits on attached nodes
reject unresolved paths, direct self-links and dependency cycles.
Invalid links after reparenting are outside the comparison.

Godot 4.7.2 can keep the former parent's last draw decision after
its final dependent unlinks. A changed layer mask refreshes it.

## Camera3D

Load a [Camera3D](../../ports/godot/camera_3d.honk) from a scene or pass
`spatial::camera_node(settings)` to `spatial::create`. Cameras start with
scale disabled. Use `spatial::camera` and `spatial::set_camera` for lens
edits. Applying a Node3D transform preserves the current lens. Pass an
attached camera ID and effective viewport pixel dimensions to `spatial::camera_view`.
Refresh the snapshot after edits or viewport changes. It contains the
adjusted transform, public projection matrix and six world clipping planes
in near, far, left, top, right, bottom order.

Use finite, well-conditioned inputs, FOV from 1 to 179 degrees, size
above 0.00001 and far greater than near. Only orthogonal views allow
nonpositive near distances. Perspective width retention uses
`spatial::LensMath` for tangent and arctangent under `spatial::HostLens`.
In frustum mode, Camera3D queries use vertical size for either aspect
setting. Rendering and culling use horizontal size with `KEEP_WIDTH`
and vertical size with `KEEP_HEIGHT`. Pass true as the fourth argument
to `camera_view` to inspect the render frustum. Ray direction assumes
a symmetric frustum while `project_position` uses
the right and top planes. `unproject_position` reports failure for zero
homogeneous weight. Viewport stretch and rendering effects are pending.

The [camera comparison](../../ports/godot/camera_3d_fingerprint.py) matched
948 snapshots and 4,740 queries against headless Godot 4.7.2 at all
three optimization levels with `honkc`. Each query records ray origin,
local and world directions, projection at a depth, unprojection, near
and frustum tests. The camera trace SHA-256 was
`d98a38900bfd04a8fb2458ab5e98042ce363429fc6325d9b9acc5ddb76bdbec1`.

## Current camera

Each retained scene has one viewport. [Camera3D selection](../../ports/godot/camera_selection.honk)
is independent of Camera2D. The first registered camera becomes current.
Later cameras can request selection with `current = true` in a scene,
`spatial::camera_node(settings, true)` or `spatial::make_current`.
`spatial::is_current` reports the viewport choice for attached cameras
and the pending request for detached cameras. A camera that leaves while
current retains its request. Use `spatial::current_camera` for the active
ID or -1 and `spatial::current_view` for a snapshot and success flag.

Clearing the active camera with `spatial::clear_current` selects the
first other registered camera by default. Pass false as the last argument
to leave the viewport without a camera. Clearing an inactive camera
leaves viewport selection unchanged. On exit, selection happens before
the last registration fills the vacated slot. A sibling move changes
child indices while preserving insertion order for entry and exit.

The [selection comparison](../../ports/godot/selection_fingerprint.py)
checks the viewport choice, each camera's current flag, parent, sibling
index, attachment and visibility. When a camera is active it adds its
adjusted transform, projection and a picking ray. All 3,271 records
matched headless Godot 4.7.2 at `-O0`, `-O1` and `-O2` with `honkc`.
The selection trace SHA-256 was
`134ed9c328c2a05842cd6859a1a454460fb9acf9824a4f37448c8e42fbf2e248`.

## Names and paths

Canvas and spatial trees share [node naming](../../ports/godot/scene_names.honk).
Read the current name with `canvas::node_name`. Use `set_name` for nonempty
UTF-8 names without NUL. Both `new_node` and `set_name` replace reserved
characters with underscores. On collision, `set_name` increments a decimal
suffix using the default project separator. `add_child` with
`force_readable_name` also uses readable suffixes.
Otherwise a missing or colliding name gets `@Class@serial` on attachment.
An unnamed first node enters the implicit Window immediately. Carry
`SceneTree.name_serial` across consecutive trees in one application.

`get_path` appends an absolute path for attached nodes. `get_path_to`
appends a relative path for nodes with a common ancestor, including
detached branches. `get_node_or_null` ignores property subnames and
returns a retained ID or -1. The Window itself has no ID. Owner-unique
`%Name` paths, rename notifications and custom separators remain unsupported.

The [name comparison](../../ports/godot/name_fingerprint.py) checks
1,182 records over 86 tree states. Each state includes sibling order,
absolute paths, every ordered pair of relative paths, their lookup results
and 22 extra path probes. It covers all 15 supported canvas classes
and Node3D, including the two instanced `Tip` nodes in the rig.
All bytes matched Godot 4.7.2 at `-O0`, `-O1` and `-O2` with `honkc`.
The name trace SHA-256 was
`fbd2ea41c321b8287a4cdf4325fcbbaf335613555e08f549858ac6f1a397e9ec`.
