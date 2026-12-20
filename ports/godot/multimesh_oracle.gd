extends RefCounted

static func edit(node: MultiMeshInstance2D, op: int, a: int, b: int):
    var mesh := node.multimesh
    match op:
        191: mesh.visible_instance_count = a
        192:
            var data := mesh.get_instance_custom_data(a)
            data.b = b / 16.0
            mesh.set_instance_custom_data(a, data)
        193:
            var transform := mesh.get_instance_transform_2d(a)
            transform.origin.x += b / 2.0
            mesh.set_instance_transform_2d(a, transform)
        194: mesh.set_instance_color(a, Color(b / 4.0, 1, 0, 1))

static func trace(file: FileAccess, items: Array):
    var holders := []
    for i in items.size():
        if items[i] is MultiMeshInstance2D and items[i].multimesh != null:
            holders.append(i)
    file.store_32(holders.size())
    var first := {}
    for i in holders:
        var mesh: MultiMesh = items[i].multimesh
        if not first.has(mesh):
            first[mesh] = i
        file.store_32(i)
        file.store_32(first[mesh])
        file.store_32(int(mesh.use_colors) + 2 * int(mesh.use_custom_data))
        file.store_32(mesh.visible_instance_count)
        file.store_32(mesh.instance_count)
        for index in mesh.instance_count:
            var transform := mesh.get_instance_transform_2d(index)
            for pair in [transform.x, transform.y, transform.origin]:
                file.store_float(pair.x)
                file.store_float(pair.y)
            if mesh.use_colors:
                var color := mesh.get_instance_color(index)
                for channel in 4:
                    file.store_float(color[channel])
            if mesh.use_custom_data:
                var data := mesh.get_instance_custom_data(index)
                for channel in 4:
                    file.store_float(data[channel])
