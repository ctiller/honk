extends SceneTree

func _initialize():
    run.call_deferred()

func vector(out: FileAccess, p: Vector3):
    out.store_float(p.x)
    out.store_float(p.y)
    out.store_float(p.z)

func observe(out: FileAccess, camera: Camera3D, file: FileAccess):
    out.store_32(camera.projection)
    out.store_32(camera.keep_aspect)
    for value in [camera.fov, camera.size, camera.near, camera.far, camera.frustum_offset.x,
                  camera.frustum_offset.y, camera.h_offset, camera.v_offset]:
        out.store_float(value)
    var m := camera.get_camera_projection()
    for i in 4:
        for j in 4:
            out.store_float(m[i][j])
    var t := camera.get_camera_transform()
    for i in 3:
        vector(out, t.basis[i])
    vector(out, t.origin)
    for plane in camera.get_frustum():
        vector(out, plane.normal)
        out.store_float(plane.d)
    for probe in file.get_32():
        var screen := Vector2(file.get_float(), file.get_float())
        var depth := file.get_float()
        var world := Vector3(file.get_float(), file.get_float(), file.get_float())
        vector(out, camera.project_ray_origin(screen))
        vector(out, camera.project_local_ray_normal(screen))
        vector(out, camera.project_ray_normal(screen))
        vector(out, camera.project_position(screen, depth))
        var pixel := camera.unproject_position(world)
        out.store_float(pixel.x)
        out.store_float(pixel.y)
        out.store_32(int(camera.is_position_behind(world)))
        out.store_32(int(camera.is_position_in_frustum(world)))

func run():
    var file := FileAccess.open("res://edits.bin", FileAccess.READ)
    var out := FileAccess.open("res://reference.bin", FileAccess.WRITE)
    var viewport := SubViewport.new()
    root.add_child(viewport)
    for stream in file.get_32():
        var scene: Node3D = load(file.get_pascal_string()).instantiate()
        viewport.add_child(scene)
        var camera: Camera3D = scene.get_node(NodePath(file.get_pascal_string()))
        for step in file.get_32():
            viewport.size = Vector2i(file.get_32(), file.get_32())
            var op := file.get_32()
            var keep := file.get_32()
            var a := PackedFloat32Array()
            for i in 8:
                a.append(file.get_float())
            if op in [1, 2, 3]:
                camera.keep_aspect = keep
                camera.h_offset = a[6]
                camera.v_offset = a[7]
            match op:
                0: pass
                1: camera.set_perspective(a[0], a[2], a[3])
                2: camera.set_orthogonal(a[1], a[2], a[3])
                3: camera.set_frustum(a[1], Vector2(a[4], a[5]), a[2], a[3])
                4: scene.position = Vector3(a[0], a[1], a[2])
                5: camera.rotation = Vector3(a[0], a[1], a[2])
                6: camera.top_level = keep != 0
                _: quit(1); return
            observe(out, camera, file)
        scene.free()
    viewport.free()
    out.close()
    quit(0 if file.get_position() == file.get_length() else 2)
