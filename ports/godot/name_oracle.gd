# Keep references in initial tree order, independent of the paths under test.
extends SceneTree

func _initialize():
    run.call_deferred()

func collect(n: Node, nodes: Array[Node]):
    nodes.push_back(n)
    for child in n.get_children():
        collect(child, nodes)

func tree_root(n: Node) -> Node:
    while n.get_parent():
        n = n.get_parent()
    return n

func observe(out: FileAccess, nodes: Array[Node], probes: Array[NodePath]):
    for n in nodes:
        out.store_pascal_string(n.name)
        out.store_32(nodes.find(n.get_parent()))
        out.store_32(n.get_index() if n.get_parent() else -1)
        var absolute := n.get_path() if n.is_inside_tree() else NodePath()
        out.store_pascal_string(String(absolute))
        out.store_32(nodes.find(n.get_node_or_null(absolute)))
        for target in nodes:
            var path := n.get_path_to(target) if tree_root(n) == tree_root(target) else NodePath()
            out.store_pascal_string(String(path))
            out.store_32(nodes.find(n.get_node_or_null(path)))
    for probe in probes:
        out.store_32(nodes.find(nodes[0].get_node_or_null(probe)))

func edit(file: FileAccess, nodes: Array[Node]) -> bool:
    var op := file.get_32()
    var n := nodes[file.get_32()]
    var arg := file.get_32()
    match op:
        0:
            # Keep an initial U+FEFF in the name. The UTF-8 decoder treats
            # it as a byte order mark at the beginning of a buffer.
            var text := PackedByteArray([32])
            text.append_array(file.get_buffer(file.get_32()))
            n.name = text.get_string_from_utf8().substr(1)
        1, 2: n.reparent(nodes[arg], op == 1)
        3: n.get_parent().remove_child(n)
        4, 5: nodes[arg].add_child(n, op == 5)
        6: n.get_parent().move_child(n, arg)
        7, 8:
            var child := Node2D.new()
            n.add_child(child, op == 8)
            nodes.push_back(child)
        _: return false
    return true

func run():
    var file := FileAccess.open("res://edits.bin", FileAccess.READ)
    var out := FileAccess.open("res://reference.bin", FileAccess.WRITE)
    for stream in file.get_32():
        var scene: Node = load(file.get_pascal_string()).instantiate()
        root.add_child(scene)
        var nodes: Array[Node] = []
        collect(scene, nodes)
        var probes: Array[NodePath] = []
        for probe in file.get_32():
            probes.push_back(NodePath(file.get_pascal_string()))
        observe(out, nodes, probes)
        for step in file.get_32():
            if not edit(file, nodes):
                quit(1)
                return
            observe(out, nodes, probes)
        for n in nodes:
            if is_instance_valid(n) and not n.get_parent():
                n.free()
        scene.free()
    out.close()
    quit(0 if file.get_position() == file.get_length() else 2)
