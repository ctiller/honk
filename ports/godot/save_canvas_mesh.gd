extends SceneTree

# Save indexed and unindexed surfaces as the engine actually packs them.
func _initialize():
    for compressed in [false, true]:
        var mesh := ArrayMesh.new()
        var arrays := []
        arrays.resize(Mesh.ARRAY_MAX)
        arrays[Mesh.ARRAY_VERTEX] = PackedVector2Array([
            Vector2(-8, -4), Vector2(8, -4), Vector2(8, 4), Vector2(-8, 4)])
        arrays[Mesh.ARRAY_TEX_UV] = PackedVector2Array([
            Vector2.ZERO, Vector2.RIGHT, Vector2.ONE, Vector2.DOWN])
        arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 2, 3, 0])
        var flags := Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES if compressed else 0
        mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, flags)
        arrays[Mesh.ARRAY_VERTEX] = PackedVector2Array([
            Vector2(-8, -4), Vector2(0, -4), Vector2(-8, 4)])
        arrays[Mesh.ARRAY_INDEX] = null
        arrays[Mesh.ARRAY_TEX_UV] = null
        arrays[Mesh.ARRAY_COLOR] = PackedColorArray([Color.CYAN, Color.CYAN, Color.CYAN])
        mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, flags)
        if ResourceSaver.save(mesh, "res://array-%d.tres" % int(compressed)) != OK:
            quit(1)
            return
    # These surfaces have the same normalized vertex buffer, but only
    # the original unshifted AABB intersects the canvas.
    for offset in [0, 64]:
        var mesh := ArrayMesh.new()
        var arrays := []
        arrays.resize(Mesh.ARRAY_MAX)
        var points := PackedVector3Array()
        for p in [Vector2(-8, -4), Vector2(8, -4), Vector2(8, 4), Vector2(-8, 4)]:
            points.append(Vector3(p.x + offset, p.y + offset, 1))
        arrays[Mesh.ARRAY_VERTEX] = points
        arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 2, 3, 0])
        mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES)
        if ResourceSaver.save(mesh, "res://packed-%d.tres" % offset) != OK:
            quit(1)
            return
        mesh.custom_aabb = AABB(Vector3(64 - offset, 64 - offset, 0), Vector3(8, 8, 1))
        if ResourceSaver.save(mesh, "res://packed-box-%d.tres" % offset) != OK:
            quit(1)
            return
    quit()
