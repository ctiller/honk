# Read identical triangle surfaces and transforms into Godot's 3D renderer.
extends SceneTree

func _initialize():
    run.call_deferred()

func vector(file: FileAccess) -> Vector3:
    return Vector3(file.get_float(), file.get_float(), file.get_float())

func surface(file: FileAccess, trace: FileAccess) -> ArrayMesh:
    var vertices := file.get_32()
    var count := file.get_32()
    var mask := file.get_32()
    var points := PackedVector3Array()
    var order := PackedInt32Array()
    for i in vertices:
        points.append(vector(file))
    for i in count:
        order.append(file.get_32())
    var arrays := []
    arrays.resize(Mesh.ARRAY_MAX)
    arrays[Mesh.ARRAY_VERTEX] = points
    if count:
        arrays[Mesh.ARRAY_INDEX] = order
    if mask & 1:
        var normals := PackedVector3Array()
        for i in vertices:
            normals.append(vector(file))
        arrays[Mesh.ARRAY_NORMAL] = normals
    if mask & 2:
        arrays[Mesh.ARRAY_TANGENT] = file.get_buffer(16 * vertices).to_float32_array()
    if mask & 4:
        var colors := PackedColorArray()
        for i in vertices:
            colors.append(Color(file.get_float(), file.get_float(), file.get_float(), file.get_float()))
        arrays[Mesh.ARRAY_COLOR] = colors
    for channel in [Mesh.ARRAY_TEX_UV, Mesh.ARRAY_TEX_UV2]:
        if mask & (8 if channel == Mesh.ARRAY_TEX_UV else 16):
            var coords := PackedVector2Array()
            for i in vertices:
                coords.append(Vector2(file.get_float(), file.get_float()))
            arrays[channel] = coords
    var mesh := ArrayMesh.new()
    mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
    var result := mesh.surface_get_arrays(0)
    var channels := [Mesh.ARRAY_VERTEX, Mesh.ARRAY_INDEX, Mesh.ARRAY_NORMAL, Mesh.ARRAY_TANGENT,
        Mesh.ARRAY_COLOR, Mesh.ARRAY_TEX_UV, Mesh.ARRAY_TEX_UV2]
    for k in channels:
        if result[k] == null:
            trace.store_32(0)
        elif k == Mesh.ARRAY_TANGENT:
            trace.store_32(result[k].size() / 4)
        else:
            trace.store_32(result[k].size())
    for k in channels:
        if result[k] != null:
            trace.store_buffer(result[k].to_byte_array())
    return mesh

func instance(file: FileAccess, stage: Node3D, meshes: Array[ArrayMesh]):
    var obj := MeshInstance3D.new()
    obj.mesh = meshes[file.get_32()]
    var parent := file.get_32()
    var material := StandardMaterial3D.new()
    material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
    material.cull_mode = file.get_32()
    obj.visible = file.get_32() == 0
    var flags := file.get_32()
    material.vertex_color_use_as_albedo = (flags & 1) != 0
    material.vertex_color_is_srgb = (flags & 2) != 0
    if flags & 4:
        material.albedo_texture = load("res://grid.png")
        material.texture_filter = BaseMaterial3D.TEXTURE_FILTER_NEAREST
    var color := vector(file)
    material.albedo_color = Color(color.x, color.y, color.z)
    obj.material_override = material
    var basis := Basis(vector(file), vector(file), vector(file))
    obj.transform = Transform3D(basis, vector(file))
    stage.get_node([".", "Pivot", "Hidden"][parent]).add_child(obj)

func trace_primitives(node: Node, ids: Array[Mesh], trace: FileAccess):
    if node is MeshInstance3D:
        trace.store_32(1)
        var mesh: Mesh = node.mesh
        if mesh == null:
            trace.store_32(-1)
        else:
            var index := ids.find(mesh)
            trace.store_32(ids.size() if index < 0 else index)
            var active: StandardMaterial3D = node.get_active_material(0)
            trace.store_float(active.albedo_color.r)
            trace.store_float(active.albedo_color.g)
            trace.store_float(active.albedo_color.b)
            trace.store_32(active.cull_mode)
            if index < 0:
                ids.append(mesh)
                var arrays := mesh.surface_get_arrays(0)
                var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
                var order: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
                trace.store_32(points.size())
                trace.store_32(order.size())
                trace.store_buffer(points.to_byte_array())
                trace.store_buffer(order.to_byte_array())
                var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
                var tangents: PackedFloat32Array = arrays[Mesh.ARRAY_TANGENT]
                var uv: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV]
                trace.store_buffer(normals.to_byte_array())
                trace.store_buffer(tangents.to_byte_array())
                trace.store_buffer(uv.to_byte_array())
                var uv2: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV2] if arrays[Mesh.ARRAY_TEX_UV2] != null else PackedVector2Array()
                trace.store_32(uv2.size())
                trace.store_buffer(uv2.to_byte_array())
    for child in node.get_children():
        trace_primitives(child, ids, trace)

func run():
    print("Adapter=", RenderingServer.get_video_adapter_name())
    var file := FileAccess.open("res://mesh.bin", FileAccess.READ)
    var out := FileAccess.open("res://godot.bin", FileAccess.WRITE)
    var trace := FileAccess.open("res://godot-geometry.bin", FileAccess.WRITE)
    var arrays := FileAccess.open("res://godot-arrays.bin", FileAccess.WRITE)
    file.get_32() # Native loader device index, selected independently by name.
    var packed: PackedScene = load("res://meshes.tscn")
    for frame in file.get_32():
        var viewport := SubViewport.new()
        viewport.size = Vector2i(48, 32)
        viewport.transparent_bg = true
        viewport.own_world_3d = true
        viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
        root.add_child(viewport)
        var view := file.get_32()
        if view == 0xffffffff:
            var path := file.get_buffer(file.get_32()).get_string_from_utf8()
            var scene: PackedScene = load(path)
            if scene == null:
                quit(1)
                return
            var root_3d := scene.instantiate()
            viewport.add_child(root_3d)
            var ids: Array[Mesh] = []
            trace_primitives(root_3d, ids, trace)
            trace.store_32(0)
        else:
            var stage: Node3D = packed.instantiate()
            viewport.add_child(stage)
            var camera: Camera3D = stage.get_node(["Perspective", "Orthogonal", "Offset", "Side", "Mirror"][view])
            camera.make_current()
            var surfaces := file.get_32()
            var objects := file.get_32()
            var meshes: Array[ArrayMesh] = []
            for i in surfaces:
                meshes.append(surface(file, arrays))
            for i in objects:
                instance(file, stage, meshes)
        await RenderingServer.frame_post_draw
        var image := viewport.get_texture().get_image()
        image.convert(Image.FORMAT_RGBA8)
        out.store_buffer(image.get_data())
        viewport.free()
    out.close()
    trace.close()
    arrays.close()
    quit(int(file.get_position() != file.get_length()))
