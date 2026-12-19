extends SceneTree

func _initialize():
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
    else:
        out.store_8(0)
    for child in node.get_children():
        describe(child, out)

func capture():
    await RenderingServer.frame_post_draw
    var args := OS.get_cmdline_user_args()
    for index in range(0, args.size(), 3):
        var output := FileAccess.open("res://inspect-%d.bin" % (index / 3), FileAccess.WRITE)
        var path := args[index]
        var viewport := SubViewport.new()
        viewport.size = Vector2i(int(args[index + 1]), int(args[index + 2]))
        viewport.transparent_bg = true
        viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
        root.add_child(viewport)
        var scene: Node = load(path).instantiate()
        viewport.add_child(scene)
        await RenderingServer.frame_post_draw
        output.store_pascal_string(path)
        output.store_pascal_string(RenderingServer.get_video_adapter_name())
        output.store_32(viewport.size.x)
        output.store_32(viewport.size.y)
        output.store_32(scene.find_children("*", "", true, false).size() + 1)
        describe(scene, output)
        var image := viewport.get_texture().get_image()
        image.convert(Image.FORMAT_RGBA8)
        output.store_buffer(image.get_data())
        viewport.free()
        output.close()
    quit()
