# Canvas meshes and sprite sheets

[MeshInstance2D and MultiMeshInstance2D](../../ports/godot/canvas_mesh.honk)
support [primitive meshes](godot_mesh.md) and version-2 ArrayMesh
triangles, including Vector2 positions with compressed UVs.
[MultiMesh](../../ports/godot/multimesh_text.honk) supports 2D affine
transforms, colors, custom data, shared edits and up to 1,048,576
instances per resource. Use a numeric `PackedFloat32Array`.
Honk zero-fills omitted buffers. Godot's getters returned zeros, but
the pixels varied with draw order.

[CanvasItemMaterial](../../ports/godot/shaders.honk) supports particle
sheets with clamped or looping frames. The phase is custom Z, zero
on ordinary sprites and meshes. The Honk shader uses `gpu::Uniform`
for the camera and `gpu::ReadStorage` for models and sheet settings.

Canvas culling supports surface bounds and custom AABBs on ArrayMesh
and MultiMesh. Changing the visible count alone retains the last draw
rectangle. Instance transforms refresh it. Extra geometry shares the 128 MiB repeat budget.

No compressed 2D normals or tangents, skeletal animation, 3D instance
buffers, particle simulation or custom shaders.

The [canvas comparison](../../ports/godot/README.md) matched Godot
4.7.2 in [156 mesh and sheet scenes](../../ports/godot/canvas_mesh_cases.py)
with 992 frames and [896 instance lists](../../ports/godot/multimesh_trace.honk)
containing 7,456 transforms. [Host checks](../../ports/godot/multimesh_test.honk)
passed at all three optimization levels.

Pixel parity is incomplete at sheet boundaries. In the separate
[precision report](../../ports/godot/sheet_precision.py), 31 of 120
looping grids differed on Iris Xe and 4 on RTX 4090 Laptop. For
example, at phase 1 on a 5×3 grid Honk wraps to the first row while
Godot sampled the last row on Iris Xe. These grids are outside the
exact [canvas results](godot.md).

```powershell
py ports/godot/fingerprint.py --honkc $compiler --godot $reference
py ports/godot/sheet_precision.py --honkc $compiler --godot $reference
```
