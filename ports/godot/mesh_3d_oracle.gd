# Read identical indexed surfaces and transforms into Godot's 3D renderer.
extends SceneTree

func _initialize():
    run.call_deferred()

func vector(file: FileAccess) -> Vector3:
    return Vector3(file.get_float(), file.get_float(), file.get_float())

func surface(file: FileAccess) -> ArrayMesh:
    var vertices := file.get_32()
    var count := file.get_32()
    var points := PackedVector3Array()
    var order := PackedInt32Array()
    for i in vertices:
        points.append(vector(file))
    for i in count:
        order.append(file.get_32())
    var arrays := []
    arrays.resize(Mesh.ARRAY_MAX)
    arrays[Mesh.ARRAY_VERTEX] = points
    arrays[Mesh.ARRAY_INDEX] = order
    var mesh := ArrayMesh.new()
    mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
    return mesh

func instance(file: FileAccess, stage: Node3D, meshes: Array[ArrayMesh]):
    var obj := MeshInstance3D.new()
    obj.mesh = meshes[file.get_32()]
    var parent := file.get_32()
    var material := StandardMaterial3D.new()
    material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
    material.cull_mode = file.get_32()
    obj.visible = file.get_32() == 0
    var color := vector(file)
    material.albedo_color = Color(color.x, color.y, color.z)
    obj.material_override = material
    var basis := Basis(vector(file), vector(file), vector(file))
    obj.transform = Transform3D(basis, vector(file))
    stage.get_node([".", "Pivot", "Hidden"][parent]).add_child(obj)

func run():
    print("Adapter=", RenderingServer.get_video_adapter_name())
    var file := FileAccess.open("res://mesh.bin", FileAccess.READ)
    var out := FileAccess.open("res://godot.bin", FileAccess.WRITE)
    file.get_32() # Native loader device index, selected independently by name.
    var packed: PackedScene = load("res://meshes.tscn")
    for frame in file.get_32():
        var viewport := SubViewport.new()
        viewport.size = Vector2i(48, 32)
        viewport.transparent_bg = true
        viewport.own_world_3d = true
        viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
        root.add_child(viewport)
        var stage: Node3D = packed.instantiate()
        viewport.add_child(stage)
        var camera: Camera3D = stage.get_node(["Perspective", "Orthogonal", "Offset", "Side", "Mirror"][file.get_32()])
        camera.make_current()
        var surfaces := file.get_32()
        var objects := file.get_32()
        var meshes: Array[ArrayMesh] = []
        for i in surfaces:
            meshes.append(surface(file))
        for i in objects:
            instance(file, stage, meshes)
        await RenderingServer.frame_post_draw
        var image := viewport.get_texture().get_image()
        image.convert(Image.FORMAT_RGBA8)
        out.store_buffer(image.get_data())
        viewport.free()
    out.close()
    quit(int(file.get_position() != file.get_length()))
