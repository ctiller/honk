extends SceneTree

func _initialize():
    if "--ticks" in OS.get_cmdline_user_args():
        Engine.physics_ticks_per_second = 60
    capture.call_deferred()

func describe(node: Node, out: FileAccess):
    out.store_pascal_string(node.name)
    out.store_pascal_string(node.get_class())
    out.store_32(node.get_child_count())
    if node is CanvasItem:
        out.store_8(1 if node.visible else 2)
        out.store_32(node.z_index)
        var t: Transform2D = node.get_transform()
        for axis in [t.x, t.y, t.origin]:
            out.store_float(axis.x)
            out.store_float(axis.y)
        for component in [node.modulate.r, node.modulate.g, node.modulate.b, node.modulate.a]:
            out.store_float(component)
    elif node is Node3D:
        out.store_8(3 if node.visible else 4)
        out.store_8(1 if node == node.get_viewport().get_camera_3d() else 0)
        var basis: Basis = node.transform.basis
        for axis in [basis.x, basis.y, basis.z, node.transform.origin]:
            out.store_float(axis.x)
            out.store_float(axis.y)
            out.store_float(axis.z)
    else:
        out.store_8(0)
    for child in node.get_children():
        describe(child, out)

func preview_edit(scene: Node, command: Array):
    var target := scene.get_node(NodePath(command[0]))
    match command[1]:
        "show":
            target.show()
        "hide":
            target.hide()
        "position":
            target.position = Vector2(command[2], command[3])
        "position3d":
            target.position = Vector3(command[2], command[3], command[4])
        "z":
            target.z_index = int(command[2])
        "camera":
            target.make_current()
        _:
            push_error("Unknown edit")

func capture():
    await RenderingServer.frame_post_draw
    var args := OS.get_cmdline_user_args()
    var ticks := PackedInt32Array()
    if args.size() > 1 and args[0] == "--ticks":
        for value in args[1].split(","):
            ticks.append(int(value))
        args = args.slice(2)
    var edits: Array = []
    if args.size() > 0 and args[0] == "--edits":
        edits = JSON.parse_string(FileAccess.get_file_as_string("res://edits.json"))
        args = args.slice(1)
    for index in range(0, args.size(), 4):
        var output := FileAccess.open("res://inspect-%d.bin" % (index / 4), FileAccess.WRITE)
        var path := args[index]
        var viewport := SubViewport.new()
        viewport.size = Vector2i(int(args[index + 1]), int(args[index + 2]))
        var dimension := int(args[index + 3])
        viewport.own_world_3d = true
        viewport.disable_3d = dimension == 2
        viewport.transparent_bg = true
        viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
        root.add_child(viewport)
        var scene: Node = load(path).instantiate()
        viewport.add_child(scene)
        if not ticks.is_empty():
            var sprites := scene.find_children("*", "AnimatedSprite2D", true, false)
            if scene is AnimatedSprite2D:
                sprites.append(scene)
            for sprite in sprites:
                sprite.set_process_internal(false)
                if sprite.get_process_delta_time() != 1.0 / 60.0:
                    push_error("unexpected sprite delta %.17f" % sprite.get_process_delta_time())
                    quit(1)
                    return
            for tick in ticks[index / 4]:
                for sprite in sprites:
                    if sprite.is_playing():
                        sprite.notification(Node.NOTIFICATION_INTERNAL_PROCESS)
        if not edits.is_empty():
            for command in edits[index / 4]:
                preview_edit(scene, command)
        await RenderingServer.frame_post_draw
        output.store_pascal_string(path)
        output.store_pascal_string(RenderingServer.get_video_adapter_name())
        output.store_32(viewport.size.x)
        output.store_32(viewport.size.y)
        output.store_8(dimension)
        output.store_32(scene.find_children("*", "", true, false).size() + 1)
        describe(scene, output)
        var image := viewport.get_texture().get_image()
        image.convert(Image.FORMAT_RGBA8)
        output.store_buffer(image.get_data())
        viewport.free()
        output.close()
    quit()
