# Drive the public Node3D API and serialize f32 observations without
# formatting through Variant strings.
extends SceneTree

func _initialize():
    run.call_deferred()

func collect(n: Node3D, nodes: Array[Node3D]):
    nodes.push_back(n)
    for child in n.get_children():
        collect(child, nodes)

func edit(file: FileAccess, nodes: Array[Node3D]) -> bool:
    var op := file.get_32()
    var n := nodes[file.get_32()]
    var arg := file.get_32()
    var v := Vector3(file.get_float(), file.get_float(), file.get_float())
    var w := file.get_float()
    match op:
        0: n.position = v
        1: n.rotation = v
        2: n.scale = v
        3: n.rotation_order = arg
        4:
            if arg:
                n.rotate_object_local(v, w)
            else:
                n.rotate(v, w)
        5: n.translate(v)
        6: n.scale_object_local(v)
        7: n.quaternion = Quaternion(v.x, v.y, v.z, w)
        8: n.orthonormalize()
        9: n.set_identity()
        10: n.global_position = v
        11: n.global_rotation = v
        12: n.global_rotate(v, w)
        13: n.global_translate(v)
        14: n.global_scale(v)
        15: n.look_at(v, Vector3.UP, arg != 0)
        16: n.top_level = arg != 0
        17: n.visible = arg != 0
        18: n.set_disable_scale(arg != 0)
        19, 20: n.reparent(nodes[arg], op == 19)
        21: n.get_parent().remove_child(n)
        22: nodes[arg].add_child(n)
        _: return false
    return true

func vector(out: FileAccess, v: Vector3):
    out.store_float(v.x)
    out.store_float(v.y)
    out.store_float(v.z)

func matrix(out: FileAccess, t: Transform3D):
    vector(out, t.basis.x)
    vector(out, t.basis.y)
    vector(out, t.basis.z)
    vector(out, t.origin)

func observe(out: FileAccess, nodes: Array[Node3D]):
    for n in nodes:
        out.store_32(nodes.find(n.get_parent()) if n.get_parent() is Node3D else -1)
        out.store_32(int(n.is_inside_tree()) | int(n.visible) << 1 | int(n.is_visible_in_tree()) << 2
            | int(n.top_level) << 3 | int(n.is_scale_disabled()) << 4)
        out.store_32(n.rotation_order)
        matrix(out, n.transform)
        vector(out, n.rotation)
        vector(out, n.scale)
        if n.is_inside_tree():
            matrix(out, n.global_transform)
            vector(out, n.global_rotation)
            out.store_float(n.global_basis.determinant())
            for p in [Vector3.ZERO, Vector3(1, -2, 3), Vector3(-0.5, 0.125, 7.25)]:
                vector(out, n.to_global(p))
                vector(out, n.to_local(p))

func run():
    var file := FileAccess.open("res://edits.bin", FileAccess.READ)
    var out := FileAccess.open("res://reference.bin", FileAccess.WRITE)
    for stream in file.get_32():
        var path := file.get_buffer(file.get_32()).get_string_from_utf8()
        var count := file.get_32()
        var scene: Node3D = load(path).instantiate()
        root.add_child(scene)
        var nodes: Array[Node3D] = []
        collect(scene, nodes)
        out.store_32(nodes.size())
        for n in nodes:
            var name_bytes := String(n.name).to_utf8_buffer()
            out.store_32(name_bytes.size())
            out.store_buffer(name_bytes)
        observe(out, nodes)
        for step in count:
            if not edit(file, nodes):
                quit(1)
                return
            observe(out, nodes)
        for n in nodes:
            if is_instance_valid(n) and not n.get_parent():
                n.free()
        scene.free()
    out.close()
    quit(0 if file.get_position() == file.get_length() else 2)
