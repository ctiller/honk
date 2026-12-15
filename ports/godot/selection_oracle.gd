# Keep IDs in initial depth-first order through moves, exits and reentry.
extends SceneTree

func _initialize():
    run.call_deferred()

func collect(n: Node3D, nodes: Array[Node3D]):
    nodes.push_back(n)
    for child in n.get_children():
        collect(child, nodes)

func vector(out: FileAccess, p: Vector3):
    out.store_float(p.x)
    out.store_float(p.y)
    out.store_float(p.z)

func observe(out: FileAccess, viewport: SubViewport, nodes: Array[Node3D]):
    var active := viewport.get_camera_3d()
    out.store_32(nodes.find(active))
    for n in nodes:
        out.store_32(nodes.find(n.get_parent()) if n.get_parent() is Node3D else -1)
        out.store_32(n.get_index() if n.get_parent() else -1)
        out.store_32(int(n.is_inside_tree()) | int(n is Camera3D) << 1
            | int(n is Camera3D and n.current) << 2 | int(n.visible) << 3)
    if active:
        var t := active.get_camera_transform()
        for i in 3:
            vector(out, t.basis[i])
        vector(out, t.origin)
        var m := active.get_camera_projection()
        for i in 4:
            for j in 4:
                out.store_float(m[i][j])
        vector(out, active.project_ray_origin(Vector2(15, 21)))
        vector(out, active.project_ray_normal(Vector2(15, 21)))

func edit(file: FileAccess, nodes: Array[Node3D]) -> bool:
    var op := file.get_32()
    var n := nodes[file.get_32()]
    var arg := file.get_32()
    var camera := n as Camera3D
    match op:
        0: camera.make_current()
        1: camera.clear_current(arg != 0)
        2: camera.current = arg != 0
        3: n.get_parent().remove_child(n)
        4: nodes[arg].add_child(n)
        5: n.get_parent().move_child(n, arg)
        6, 7: n.reparent(nodes[arg], op == 6)
        8: n.visible = arg != 0
        9: camera.fov = arg
        10: n.position = Vector3(arg, -1, 2)
        _: return false
    return true

func run():
    var file := FileAccess.open("res://edits.bin", FileAccess.READ)
    var out := FileAccess.open("res://reference.bin", FileAccess.WRITE)
    var viewport := SubViewport.new()
    viewport.size = Vector2i(640, 360)
    root.add_child(viewport)
    for stream in file.get_32():
        var scene: Node3D = load(file.get_pascal_string()).instantiate()
        var nodes: Array[Node3D] = []
        collect(scene, nodes)
        viewport.add_child(scene)
        out.store_32(nodes.size())
        for n in nodes:
            out.store_pascal_string(n.name)
        observe(out, viewport, nodes)
        for step in file.get_32():
            if not edit(file, nodes):
                quit(1)
                return
            observe(out, viewport, nodes)
        for n in nodes:
            if is_instance_valid(n) and not n.get_parent():
                n.free()
        scene.free()
    viewport.free()
    out.close()
    quit(0 if file.get_position() == file.get_length() else 2)
