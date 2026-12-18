# Build fixtures with the same ResourceSaver as the rendering oracle.
extends SceneTree

func save(mesh: ArrayMesh, label: String) -> bool:
    return ResourceSaver.save(mesh, "res://primitive/" + label + ".tres") == OK

func save_frame(label: String, tangent: Vector2, handedness: int, compressed: bool) -> bool:
    var frame := ArrayMesh.new()
    var a := []
    a.resize(Mesh.ARRAY_MAX)
    a[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-1.5, -1, 0), Vector3(-1.5, 1, 0),
        Vector3(1.5, 1, 0), Vector3(1.5, -1, 0)])
    a[Mesh.ARRAY_NORMAL] = PackedVector3Array([Vector3.BACK, Vector3.BACK, Vector3.BACK, Vector3.BACK])
    var axes := PackedFloat32Array()
    for i in 4:
        axes.append_array(PackedFloat32Array([tangent.x, tangent.y, 0, handedness]))
    a[Mesh.ARRAY_TANGENT] = axes
    a[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2.DOWN, Vector2.ZERO, Vector2.RIGHT, Vector2.ONE])
    a[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 2, 3, 0])
    var flags := Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES if compressed else 0
    frame.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, flags)
    return save(frame, label)

func _initialize():
    var mesh := ArrayMesh.new()
    var compressed := ArrayMesh.new()
    var hybrid := ArrayMesh.new()
    for i in 4:
        var a := []
        a.resize(Mesh.ARRAY_MAX)
        var x := -1.375 + 0.75 * i
        a[Mesh.ARRAY_VERTEX] = PackedVector3Array([
            Vector3(x, -0.75, 0), Vector3(x + 0.25, 0.75, 0), Vector3(x + 0.5, -0.75, 0)])
        if i & 1:
            a[Mesh.ARRAY_INDEX] = PackedInt32Array([1, 2, 0])
            a[Mesh.ARRAY_NORMAL] = PackedVector3Array([Vector3.FORWARD, Vector3.LEFT, Vector3.UP])
        if i & 2:
            a[Mesh.ARRAY_COLOR] = PackedColorArray([Color.RED, Color.GREEN, Color.BLUE])
            a[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2.ZERO, Vector2.DOWN, Vector2.RIGHT])
            a[Mesh.ARRAY_TEX_UV2] = PackedVector2Array([Vector2.LEFT, Vector2.UP, Vector2.ONE])
        mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
        var mat := StandardMaterial3D.new()
        mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
        mat.albedo_color = [Color.RED, Color.GREEN, Color.WHITE, Color.WHITE][i]
        mat.vertex_color_use_as_albedo = (i & 2) != 0
        mesh.surface_set_material(i, mat)
        mesh.surface_set_name(i, "Face %d" % i)
        var flags := Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES
        compressed.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, flags)
        if i == 3:
            # Six vertices force format 4. Reference the second triple.
            a[Mesh.ARRAY_TANGENT] = PackedFloat32Array([1, 0, 0, -1, 0, 1, 0, 1, 0, 0, 1, -1])
            for k in [Mesh.ARRAY_VERTEX, Mesh.ARRAY_NORMAL, Mesh.ARRAY_TANGENT, Mesh.ARRAY_COLOR,
                    Mesh.ARRAY_TEX_UV, Mesh.ARRAY_TEX_UV2]:
                a[k] = a[k] + a[k]
            a[Mesh.ARRAY_INDEX] = PackedInt32Array([4, 5, 3])
        hybrid.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {},
            flags | Mesh.ARRAY_FLAG_USE_DYNAMIC_UPDATE if i >= 2 else 0)
        for target in [compressed, hybrid]:
            target.surface_set_material(i, mat)
            target.surface_set_name(i, mesh.surface_get_name(i))
    if not save(mesh, "numeric") or not save(compressed, "compressed") or not save(hybrid, "hybrid"):
        quit(1)
        return
    for compressed_frame in [false, true]:
        for handedness in [-1, 1]:
            var label := "frame-%d-%d" % [int(compressed_frame), handedness]
            if not save_frame(label, Vector2.DOWN, handedness, compressed_frame):
                quit(1)
                return
    if not save_frame("frame-tilt", Vector2.ONE.normalized(), 1, false):
        quit(1)
        return
    # Exercise both sides of the 16-bit index limit and format 4.
    var large := ArrayMesh.new()
    for n in [65536, 65537]:
        var a := []
        a.resize(Mesh.ARRAY_MAX)
        var points := PackedVector3Array()
        points.resize(n)
        var x := -1.25 if n == 65536 else 0.25
        points[0] = Vector3(x, -0.75, 0)
        points[1] = Vector3(x + 0.5, 0.75, 0)
        points[n - 1] = Vector3(x + 1, -0.75, 0)
        a[Mesh.ARRAY_VERTEX] = points
        a[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, n - 1])
        large.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, Mesh.ARRAY_FLAG_USE_DYNAMIC_UPDATE)
        var i := large.get_surface_count() - 1
        large.surface_set_material(i, mesh.surface_get_material(i))
        large.surface_set_name(i, "Δ%d" % n)
    quit(0 if save(large, "large") else 1)
