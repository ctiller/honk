# Offscreen reference for fingerprint.py. All drawing is done by Godot.
extends SceneTree

const Styles = preload("style_oracle.gd")
const Instances = preload("multimesh_oracle.gd")

class Batch extends Node2D:
    var commands := []
    func _draw():
        for cmd in commands:
            match cmd[0]:
                0: draw_rect(cmd[1], cmd[2])
                1: draw_set_transform_matrix(cmd[1])
                2: draw_colored_polygon(cmd[1], cmd[2])
                3: draw_texture_rect_region(cmd[1], cmd[2], cmd[3], cmd[4])
                5: RenderingServer.canvas_item_add_triangle_array(get_canvas_item(), cmd[1], cmd[2],
                    PackedColorArray([Color.WHITE]), cmd[3], PackedInt32Array(), PackedFloat32Array(), cmd[4].get_rid())

func read_transform(file: FileAccess) -> Transform2D:
    var x := Vector2(file.get_float(), file.get_float())
    var y := Vector2(file.get_float(), file.get_float())
    var origin := Vector2(file.get_float(), file.get_float())
    return Transform2D(x, y, origin)

func read_color(file: FileAccess) -> Color:
    return Color(file.get_float(), file.get_float(), file.get_float(), file.get_float())

func read_texture(file: FileAccess) -> ImageTexture:
    var w := file.get_32()
    var h := file.get_32()
    var image := Image.create_from_data(w, h, false, Image.FORMAT_RGBA8, file.get_buffer(w*h*4))
    return ImageTexture.create_from_image(image)

func read_sprite(file: FileAccess, sprite: Sprite2D):
    if file.get_32() != 1 or file.get_32() != 4:
        quit(1)
        return
    sprite.texture = read_texture(file)
    var flags := file.get_32()
    sprite.centered = (flags & 1) != 0
    sprite.flip_h = (flags & 2) != 0
    sprite.flip_v = (flags & 4) != 0
    sprite.region_enabled = (flags & 8) != 0
    sprite.hframes = file.get_32()
    sprite.vframes = file.get_32()
    sprite.frame = file.get_32()
    sprite.offset = Vector2(file.get_float(), file.get_float())
    sprite.region_rect = Rect2(file.get_float(), file.get_float(), file.get_float(), file.get_float())

func read_commands(file: FileAccess, item: Batch):
    for j in file.get_32():
        match file.get_32():
            0:
                var rect := Rect2(file.get_float(), file.get_float(), file.get_float(), file.get_float())
                item.commands.append([0, rect, read_color(file)])
            1:
                item.commands.append([1, read_transform(file)])
            2:
                var points := PackedVector2Array()
                for k in 3:
                    points.append(Vector2(file.get_float(), file.get_float()))
                item.commands.append([2, points, read_color(file)])
            3:
                var texture := read_texture(file)
                var dst := Rect2(file.get_float(), file.get_float(), file.get_float(), file.get_float())
                var src := Rect2(file.get_float(), file.get_float(), file.get_float(), file.get_float())
                var tint := read_color(file)
                item.commands.append([3, texture, dst, src, tint])
            5:
                var texture := read_texture(file)
                var vertices := PackedVector2Array()
                var coords := PackedVector2Array()
                var indices := PackedInt32Array()
                for y in 32:
                    for x in 32:
                        var p := Vector2(x, y)
                        var uv := Vector2(file.get_float(), file.get_float())
                        var base := vertices.size()
                        vertices.append_array(PackedVector2Array([p, p + Vector2.DOWN, p + Vector2.ONE, p + Vector2.RIGHT]))
                        coords.append_array(PackedVector2Array([uv, uv, uv, uv]))
                        indices.append_array(PackedInt32Array([base, base + 1, base + 2, base, base + 2, base + 3]))
                item.commands.append([5, indices, vertices, coords, texture])
            _:
                quit(1)
                return

func signed_word(file: FileAccess) -> int:
    var value := file.get_32()
    return value - 0x100000000 if value >= 0x80000000 else value

var signals := PackedByteArray()

func trace(out: FileAccess, sprite: AnimatedSprite2D):
    out.store_pascal_string(sprite.animation)
    out.store_32(sprite.frame)
    out.store_float(sprite.frame_progress)
    out.store_float(sprite.get_playing_speed())
    out.store_8(int(sprite.is_playing()))
    out.store_32(signals.size())
    out.store_buffer(signals)
    signals.clear()

func sampler(node: Node) -> CanvasTexture:
    if not (node is Sprite2D or node is TextureRect or node is NinePatchRect or node is Polygon2D or node is Line2D):
        return null
    var texture: Texture2D = node.texture
    while texture is AtlasTexture:
        texture = texture.atlas
    return texture as CanvasTexture

func edit(file: FileAccess, items: Array, viewport: SubViewport) -> Node:
    var op := file.get_32()
    var node = items[file.get_32()]
    var a := signed_word(file)
    var b := signed_word(file)
    match op:
        0: node.position = Vector2(a, b)
        1: node.get_parent().move_child(node, a)
        2: node.reparent(items[a], b != 0)
        3: node.visible = a != 0
        4: node.z_index = a
        5: node.y_sort_enabled = a != 0
        6:
            node.get_parent().remove_child(node)
            return items[0]
        7: items[a].add_child(node)
        8: node.rotation = a * 0.125
        9: node.scale = Vector2(a, b)
        10: node.skew = a * 0.125
        11:
            var sprite := node as AnimatedSprite2D
            sprite.play(file.get_pascal_string(), a * 0.125, b != 0)
            sprite.set_process_internal(false)
        12:
            var sprite := node as AnimatedSprite2D
            if sprite.get_process_delta_time() != 0.125:
                push_error("expected a fixed 125 ms process delta")
                quit(1)
            for tick in a:
                if sprite.is_playing():
                    sprite.notification(Node.NOTIFICATION_INTERNAL_PROCESS)
        13: (node as AnimatedSprite2D).pause()
        14: (node as AnimatedSprite2D).stop()
        15: (node as AnimatedSprite2D).set_frame_and_progress(a, b * 0.125)
        16: (node as AnimatedSprite2D).speed_scale = a * 0.125
        17: (node as AnimatedSprite2D).frame = a
        18: (node as Camera2D).enabled = a != 0
        19: (node as Camera2D).make_current()
        20: (node as Camera2D).zoom = Vector2(a, b) * 0.25
        21: (node as Camera2D).offset = Vector2(a, b) * 0.5
        22: (node as Camera2D).ignore_rotation = a != 0
        23: (node as Camera2D).anchor_mode = a
        24: (node as Camera2D).limit_enabled = a != 0
        25: pass # Advance one tick without changing the node.
        26: (node as Camera2D).drag_horizontal_offset = a * 0.125
        27: (node as Camera2D).drag_vertical_offset = a * 0.125
        28: (node as CanvasLayer).layer = a
        29: (node as CanvasLayer).follow_viewport_enabled = a != 0
        30: (node as CanvasLayer).follow_viewport_scale = a * 0.125
        31: (node as CanvasLayer).offset = Vector2(a, b) * 0.5
        32: (node as Parallax2D).scroll_offset = Vector2(a, b) * 0.25
        33: (node as Parallax2D).screen_offset = Vector2(a, b) * 0.25
        34: (node as Parallax2D).repeat_size = Vector2(a, b)
        35: (node as Parallax2D).repeat_times = a
        36: (node as Parallax2D).autoscroll = Vector2(a, b)
        37: (node as Parallax2D).follow_viewport = a != 0
        38: (node as Parallax2D).ignore_camera_scroll = a != 0
        39: (node as Parallax2D).scroll_scale = Vector2(a, b) * 0.25
        40: (node as Parallax2D).limit_begin = Vector2(a, b)
        41: (node as Parallax2D).limit_end = Vector2(a, b)
        42: (node as Control).size = Vector2(a, b)
        43: (node as Control).pivot_offset = Vector2(a, b) * 0.5
        44: (node as Control).pivot_offset_ratio = Vector2(a, b) * 0.125
        45: (node as Control).set_offset(a, b * 0.25)
        46: (node as Control).set_anchor(a, b * 0.125)
        47: (node as Control).layout_direction = a
        48:
            (node as Control).grow_horizontal = a
            (node as Control).grow_vertical = b
        49: (node as Control).clip_contents = a != 0
        50: (node as TextureRect).stretch_mode = a
        51: (node as TextureRect).expand_mode = a
        52:
            (node as TextureRect).flip_h = a != 0
            (node as TextureRect).flip_v = b != 0
        53:
            (node as TextureRect).expand_mode = a
            (node as Control).size = Vector2(b >> 8, b & 255)
        54: node.texture = null if a < 0 else items[a].texture
        55: (node as Sprite2D).hframes = a
        56: (node as Sprite2D).vframes = a
        57: (node as Sprite2D).frame = a
        58: (node as Sprite2D).frame_coords = Vector2i(a, b)
        59: (node as Sprite2D).centered = a != 0
        60: (node as Sprite2D).offset = Vector2(a, b) * 0.25
        61:
            (node as Sprite2D).flip_h = a != 0
            (node as Sprite2D).flip_v = b != 0
        62: (node as Sprite2D).region_enabled = a != 0
        63: (node as Sprite2D).region_rect.position = Vector2(a, b)
        64: (node as Sprite2D).region_rect.size = Vector2(a, b)
        65: (node as Sprite2D).region_filter_clip_enabled = a != 0
        66: node.texture_filter = a
        67: node.texture_repeat = a
        68: sampler(node).texture_filter = a
        69: sampler(node).texture_repeat = a
        70: viewport.canvas_item_default_texture_filter = a
        71: viewport.canvas_item_default_texture_repeat = a
        72: (node as Light2D).enabled = a != 0
        73: (node as Light2D).energy = a * 0.125
        74: (node as Light2D).blend_mode = a
        75:
            (node as Light2D).range_layer_min = a
            (node as Light2D).range_layer_max = b
        76: (node as Light2D).color = Color(a & 15, (a >> 4) & 15, (a >> 8) & 15, b) * 0.125
        77: (node as PointLight2D).texture_scale = a * 0.25
        78: (node as PointLight2D).offset = Vector2(a, b) * 0.5
        79:
            (node as Light2D).range_z_min = a
            (node as Light2D).range_z_max = b
        80: (node as Light2D).range_item_cull_mask = a
        81: (node as CanvasItem).light_mask = a
        82: (node as Light2D).height = a * 0.125
        83: sampler(node).normal_texture = null if a < 0 else items[a].texture
        84: sampler(node).specular_texture = null if a < 0 else items[a].texture
        85: sampler(node).specular_color = Color(a & 15, (a >> 4) & 15, (a >> 8) & 15, b) * 0.125
        86: sampler(node).specular_shininess = a / 1024.0
        87: node.position = Vector2(a, b) * 0.5
        88: (node as NinePatchRect).set_patch_margin(a, b)
        89:
            (node as NinePatchRect).axis_stretch_horizontal = a
            (node as NinePatchRect).axis_stretch_vertical = b
        90: (node as NinePatchRect).draw_center = a != 0
        91: (node as NinePatchRect).region_rect.position = Vector2(a, b) * 0.5
        92: (node as NinePatchRect).region_rect.size = Vector2(a, b) * 0.5
        93: (node as Polygon2D).polygon = PackedVector2Array() if a < 0 else items[a].polygon
        94: (node as Polygon2D).uv = PackedVector2Array() if a < 0 else items[a].uv
        95: (node as Polygon2D).vertex_colors = PackedColorArray() if a < 0 else items[a].vertex_colors
        96: (node as Polygon2D).polygons = [] if a < 0 else items[a].polygons
        97:
            var points := (node as Polygon2D).polygon
            points[a] = Vector2(b >> 8, b & 255) * 0.25
            node.polygon = points
        98:
            var uv := (node as Polygon2D).uv
            uv[a] = Vector2(b >> 8, b & 255) * 0.25
            node.uv = uv
        99: (node as Polygon2D).color = Color(a & 15, (a >> 4) & 15, (a >> 8) & 15, b) * 0.125
        100: (node as Polygon2D).offset = Vector2(a, b) * 0.25
        101: (node as Polygon2D).texture_offset = Vector2(a, b) * 0.25
        102: (node as Polygon2D).texture_scale = Vector2(a, b) * 0.25
        103: (node as Polygon2D).texture_rotation = a * 0.125
        104: (node as Polygon2D).invert_enabled = a != 0
        105: (node as Polygon2D).invert_border = a * 0.25
        106: (node as Polygon2D).antialiased = a != 0
        107:
            if a < 0:
                (node as Line2D).clear_points()
            else:
                (node as Line2D).points = items[a].points
        108, 110:
            var point := Vector2(b >> 16, (b & 65535) - (65536 if b & 32768 else 0)) * 0.25
            if op == 108:
                (node as Line2D).add_point(point, a)
            else:
                (node as Line2D).set_point_position(a, point)
        109: (node as Line2D).remove_point(a)
        111: (node as Line2D).closed = a != 0
        112: (node as Line2D).width = a * 0.25
        113: (node as Line2D).default_color = Color(a & 15, (a >> 4) & 15, (a >> 8) & 15, b) * 0.125
        114: (node as Line2D).joint_mode = a
        115:
            (node as Line2D).begin_cap_mode = a
            (node as Line2D).end_cap_mode = b
        116: (node as Line2D).round_precision = a
        117: (node as Line2D).sharp_limit = a * 0.125
        118: (node as Line2D).texture_mode = a
        119: (node as Line2D).antialiased = a != 0
        120: (node as Line2D).gradient = null if a < 0 else items[a].gradient
        121: (node as Line2D).width_curve = null if a < 0 else items[a].width_curve
        122: gradient_of(node).set_color(a, stop_color(b))
        123: gradient_of(node).set_offset(a, b / 32.0)
        124: gradient_of(node).add_point(a / 32.0, stop_color(b))
        125: gradient_of(node).remove_point(a)
        126: gradient_of(node).reverse()
        127:
            gradient_of(node).interpolation_mode = a
            gradient_of(node).interpolation_color_space = b
        128: (node as Line2D).width_curve.set_point_value(a, b / 32.0)
        129: (node as Line2D).width_curve.set_point_offset(a, b / 32.0)
        130: (node as Line2D).width_curve.add_point(Vector2(a, b) / 32.0)
        131: (node as Line2D).width_curve.remove_point(a)
        132: (node as Line2D).width_curve.set_point_left_tangent(a, b / 32.0)
        133: (node as Line2D).width_curve.set_point_right_tangent(a, b / 32.0)
        134: (node as Line2D).width_curve.set_point_left_mode(a, b)
        135: (node as Line2D).width_curve.set_point_right_mode(a, b)
        136: (node as Line2D).width_curve.bake_resolution = a
        137: (node as Line2D).width_curve.clear_points()
        138: (node as Line2D).width_curve.point_count = a
        139:
            node.size_flags_horizontal = a
            node.size_flags_vertical = b
        140: node.use_top_left = a != 0
        141: node.add_theme_constant_override(["margin_left", "margin_top", "margin_right", "margin_bottom"][a], b)
        142: node.custom_minimum_size = Vector2(a, b)
        143: node.custom_maximum_size = Vector2(a, b)
        144: node.propagate_maximum_size = a != 0
        145: node.alignment = a
        146: node.vertical = a != 0
        147: node.add_theme_constant_override("separation", a)
        148: node.size_flags_stretch_ratio = a * 0.25
        149: node.ratio = a * 0.125
        150: node.stretch_mode = a
        151:
            node.alignment_horizontal = a
            node.alignment_vertical = b
        152: node.columns = a
        153: node.add_theme_constant_override("h_separation" if a == 0 else "v_separation", b)
        154: node.last_wrap_alignment = a
        155: node.reverse_fill = a != 0
        156: (node as ReferenceRect).editor_only = a != 0
        157: (node as ReferenceRect).border_width = a * 0.25
        158: (node as ReferenceRect).border_color = Color(a * 0.25, 0.5, 1, b * 0.25)
        159, 160, 161, 162, 163, 164, 165: Styles.edit(node, items, op, a, b)
        166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178:
            Styles.edit_flat(Styles.style(node), op, a, b)
        179, 180, 181, 182, 183, 184, 185, 186:
            Styles.edit_texture(Styles.style(node), items, op, a, b)
        187, 188, 189, 190: Styles.edit_theme(node, items, op, a, b)
        191, 192, 193, 194: Instances.edit(node, op, a, b)
        _: quit(1)
    return node

func read_project(file: FileAccess, viewport: SubViewport) -> Array:
    var path := file.get_pascal_string()
    var target := file.get_pascal_string()
    var packed := ResourceLoader.load(path) as PackedScene
    var scene := packed.instantiate()
    viewport.add_child(scene)
    var node := scene.get_node(target)
    # Drive the engine's own process notification explicitly between
    # readbacks. Freeze every player, including the root and non-targets.
    if scene is AnimatedSprite2D:
        scene.set_process_internal(false)
    for sprite in scene.find_children("*", "AnimatedSprite2D", true, false):
        sprite.set_process_internal(false)
    if node is AnimatedSprite2D:
        node.frame_changed.connect(func(): signals.append(1))
        node.animation_changed.connect(func(): signals.append(2))
        node.animation_looped.connect(func(): signals.append(3))
        node.animation_finished.connect(func(): signals.append(4))
    return [node]

func read_scene(file: FileAccess, viewport: SubViewport) -> Array:
    var parent := Node2D.new()
    parent.transform = read_transform(file)
    parent.modulate = read_color(file)
    parent.self_modulate = read_color(file)
    parent.visible = file.get_32() != 0
    viewport.add_child(parent)
    var items := []
    for id in file.get_32():
        var owner_id := file.get_32()
        var z := signed_word(file)
        var flags := file.get_32()
        var node: Node2D = Sprite2D.new() if (flags & 8) != 0 else Batch.new()
        node.texture_filter = (flags >> 5) & 3
        node.texture_repeat = (flags >> 7) & 3
        node.visibility_layer = file.get_32()
        node.y_sort_enabled = (flags & 16) != 0
        node.transform = read_transform(file)
        node.modulate = read_color(file)
        node.self_modulate = read_color(file)
        node.visible = (flags & 1) != 0
        node.z_as_relative = (flags & 2) != 0
        node.show_behind_parent = (flags & 4) != 0
        node.z_index = z
        if node is Sprite2D:
            read_sprite(file, node)
        else:
            read_commands(file, node)
        if id == 0:
            parent.add_child(node)
        else:
            items[owner_id].add_child(node)
        items.append(node)
    return items

func trace_camera(out: FileAccess, viewport: SubViewport, items: Array, item: Node, motion: bool):
    var camera := viewport.get_camera_2d()
    var center := Vector2.ZERO
    if camera:
        if motion:
            # make_current can re-enable automatic processing.
            camera.set_process_internal(false)
        camera.force_update_scroll()
        center = camera.get_screen_center_position()
        assert(items.has(camera))
    out.store_32(items.find(camera))
    var t := viewport.canvas_transform
    for pair in [t.x, t.y, t.origin, center]:
        out.store_float(pair.x)
        out.store_float(pair.y)
    if motion:
        var target := camera.get_target_position()
        out.store_float(target.x)
        out.store_float(target.y)
        out.store_float(camera.get_screen_rotation())
    for point in [Vector2.ZERO, Vector2.RIGHT, Vector2.DOWN, Vector2(5, -3)]:
        var transform: Transform2D = item.get_final_transform() if item is CanvasLayer else item.get_global_transform_with_canvas()
        var screen: Vector2 = transform * point
        out.store_float(screen.x)
        out.store_float(screen.y)

func trace_controls(out: FileAccess, items: Array):
    var controls := items.filter(func(item): return item is Control)
    out.store_32(controls.size())
    for node in controls:
        var c := node as Control
        out.store_32(items.find(c))
        out.store_32(int(c.is_layout_rtl()))
        for pair in [c.position, c.size, c.get_combined_pivot_offset()]:
            out.store_float(pair.x)
            out.store_float(pair.y)
        for side in 4:
            out.store_float(c.get_anchor(side))
            out.store_float(c.get_offset(side))

func trace_flows(out: FileAccess, items: Array):
    var flows := items.filter(func(item): return item is FlowContainer)
    out.store_32(flows.size())
    for flow in flows:
        out.store_32(items.find(flow))
        out.store_32(flow.get_line_count())

func channel_node(items: Array, image: Texture2D) -> int:
    if image == null:
        return -1
    for i in items.size():
        var node = items[i]
        if node is Sprite2D or node is TextureRect or node is NinePatchRect or node is Polygon2D or node is Line2D or node is PointLight2D:
            if node.texture == image:
                return i
    return -2

func line_resource_node(items: Array, resource: Resource) -> int:
    if resource == null:
        return -1
    for i in items.size():
        var node := items[i] as Line2D
        if node and (node.gradient == resource or node.width_curve == resource):
            return i
    return -2

func stop_color(word: int) -> Color:
    return Color(word & 15, (word >> 4) & 15, (word >> 8) & 15, (word >> 12) & 15) * 0.125

func gradient_of(node: Node) -> Gradient:
    if node is Line2D:
        return node.gradient
    if node is Sprite2D or node is TextureRect or node is NinePatchRect or node is Polygon2D or node is PointLight2D:
        var texture: Texture2D = node.texture
        while texture is AtlasTexture or texture is CanvasTexture:
            texture = texture.atlas if texture is AtlasTexture else texture.diffuse_texture
        if texture is GradientTexture1D or texture is GradientTexture2D:
            return texture.gradient
    return null

func trace_resources(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return gradient_of(n) != null or (n is Line2D and n.width_curve != null))
    out.store_32(nodes.size())
    for node in nodes:
        var g := gradient_of(node)
        var c: Curve = node.width_curve if node is Line2D else null
        out.store_32(items.find(node))
        out.store_32(g.interpolation_mode + 1 if g else 0)
        out.store_32(g.interpolation_color_space if g else 0)
        out.store_32(g.get_point_count() if g else 0)
        out.store_32(c.bake_resolution if c else 0)
        out.store_32(c.point_count if c else 0)
        if g:
            for i in g.get_point_count():
                out.store_float(g.get_offset(i))
                for j in 4:
                    out.store_float(g.get_color(i)[j])
        if c:
            for value in [c.min_value, c.max_value, c.min_domain, c.max_domain]:
                out.store_float(value)
            for i in c.point_count:
                var point := c.get_point_position(i)
                out.store_float(point.x)
                out.store_float(point.y)
                out.store_float(c.get_point_left_tangent(i))
                out.store_float(c.get_point_right_tangent(i))
                out.store_32(c.get_point_left_mode(i))
                out.store_32(c.get_point_right_mode(i))
            for x in [0.0, 0.125, 0.375, 0.75, 1.0]:
                # Curve::_bake leaves both endpoints unwritten with no knots.
                out.store_float(c.sample_baked(x) if c.point_count else c.sample(x))

func trace_lines(out: FileAccess, items: Array):
    var lines := items.filter(func(n): return n is Line2D)
    out.store_32(lines.size())
    for line: Line2D in lines:
        out.store_32(items.find(line))
        out.store_32(channel_node(items, line.texture))
        out.store_32(line_resource_node(items, line.gradient))
        out.store_32(line_resource_node(items, line.width_curve))
        out.store_32(int(line.closed))
        out.store_32(line.joint_mode)
        out.store_32(line.begin_cap_mode)
        out.store_32(line.end_cap_mode)
        out.store_32(line.round_precision)
        out.store_32(line.texture_mode)
        out.store_32(int(line.antialiased))
        out.store_float(line.width)
        out.store_float(line.sharp_limit)
        for i in 4:
            out.store_float(line.default_color[i])
        out.store_32(line.get_point_count())
        for i in line.get_point_count():
            var point := line.get_point_position(i)
            out.store_float(point.x)
            out.store_float(point.y)

func trace_polygons(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return n is Polygon2D)
    out.store_32(nodes.size())
    for node: Polygon2D in nodes:
        out.store_32(items.find(node))
        out.store_32(channel_node(items, node.texture))
        out.store_32(node.internal_vertex_count)
        out.store_32(int(node.invert_enabled))
        out.store_32(int(node.antialiased))
        out.store_float(node.invert_border)
        for pair in [node.offset, node.texture_offset, node.texture_scale]:
            out.store_float(pair.x)
            out.store_float(pair.y)
        for i in 4:
            out.store_float(node.color[i])
        out.store_32(node.polygon.size())
        out.store_32(node.uv.size())
        out.store_32(node.vertex_colors.size())
        out.store_32(node.polygons.size())
        for points in [node.polygon, node.uv]:
            for point in points:
                out.store_float(point.x)
                out.store_float(point.y)
        for color in node.vertex_colors:
            for i in 4:
                out.store_float(color[i])
        for face in node.polygons:
            out.store_32(face.size())
            for index in face:
                out.store_32(index)

func trace_sampling(out: FileAccess, items: Array, viewport: SubViewport, channels: bool):
    out.store_32(viewport.canvas_item_default_texture_filter)
    out.store_32(viewport.canvas_item_default_texture_repeat)
    var nodes := items.filter(func(n): return n is CanvasItem)
    out.store_32(nodes.size())
    for node: CanvasItem in nodes:
        out.store_32(items.find(node))
        out.store_32(node.texture_filter)
        out.store_32(node.texture_repeat)
        var texture := sampler(node)
        out.store_32(texture.texture_filter if texture else 0)
        out.store_32(texture.texture_repeat if texture else 0)
    if channels:
        var mapped := nodes.filter(func(n): return sampler(n) != null)
        out.store_32(mapped.size())
        for node in mapped:
            var surface := sampler(node)
            out.store_32(items.find(node))
            out.store_32(channel_node(items, surface.normal_texture))
            out.store_32(channel_node(items, surface.specular_texture))
            for i in 4:
                out.store_float(surface.specular_color[i])
            out.store_float(surface.specular_shininess)

func trace_sprites(out: FileAccess, items: Array):
    var sprites := items.filter(func(n): return n is Sprite2D)
    out.store_32(sprites.size())
    for sprite: Sprite2D in sprites:
        out.store_32(items.find(sprite))
        var rect := sprite.get_rect()
        for pair in [rect.position, rect.size]:
            out.store_float(pair.x)
            out.store_float(pair.y)
        for y in 32:
            var row := 0
            for x in 32:
                if sprite.is_pixel_opaque(Vector2(x, y) / 2.0 - Vector2(6, 6)):
                    row |= 1 << x
            out.store_32(row)

func trace_parallax(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return n is Parallax2D)
    out.store_32(nodes.size())
    for p: Parallax2D in nodes:
        out.store_32(items.find(p))
        out.store_32(int(p.is_processing_internal()))
        out.store_32(p.repeat_times)
        for pair in [p.position, p.screen_offset, p.scroll_offset, p.repeat_size, p.get_global_transform_with_canvas().origin]:
            out.store_float(pair.x)
            out.store_float(pair.y)

func _initialize():
    run.call_deferred()

func run():
    # Start on a frame boundary so every readback spans one full
    # physics tick, including the first scene in a filtered run.
    await RenderingServer.frame_post_draw
    print("Adapter=", RenderingServer.get_video_adapter_name())
    var file := FileAccess.open(OS.get_cmdline_user_args()[0], FileAccess.READ)
    var count := file.get_32()
    var output := FileAccess.open(OS.get_cmdline_user_args()[1], FileAccess.WRITE)
    var playback := FileAccess.open(OS.get_cmdline_user_args()[2], FileAccess.WRITE)
    var cameras := FileAccess.open(OS.get_cmdline_user_args()[3], FileAccess.WRITE)
    for i in count:
        var viewport := SubViewport.new()
        viewport.canvas_cull_mask = file.get_32()
        var options := file.get_32()
        viewport.snap_2d_transforms_to_pixel = (options & 1) != 0
        viewport.snap_2d_vertices_to_pixel = (options & 2) != 0
        viewport.gui_snap_controls_to_pixels = (options & 256) == 0
        if options & (1024 | 16384):
            viewport.canvas_item_default_texture_filter = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_FILTER_LINEAR
            viewport.canvas_item_default_texture_repeat = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_REPEAT_DISABLED
        viewport.size = Vector2i(32, 32)
        viewport.transparent_bg = true
        viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
        root.add_child(viewport)
        signals.clear()
        var items := read_project(file, viewport) if (options & 4) != 0 else read_scene(file, viewport)
        var names: Array[String] = []
        if options & 64:
            for query in file.get_32():
                var path := file.get_pascal_string()
                var resource := ResourceLoader.get_cached_ref(path)
                if resource == null:
                    push_error("missing resource " + path)
                    quit(1)
                    return
                names.append(resource.resource_name)
        if options & 8:
            items.append_array(items[0].find_children("*", "Node", true, false))
        if options & 16:
            var camera := viewport.get_camera_2d()
            # Explicit scroll ticks only. A transform notification would
            # otherwise advance rotation again before the image readback.
            camera.set_process_internal(false)
            camera.set_notify_transform(false)
            camera.force_update_transform() # Flush the pending tree-entry notification.
            if camera.get_process_delta_time() != 0.125:
                push_error("expected a fixed 125 ms camera delta")
                quit(1)
        var edits := file.get_32()
        for frame in edits + 1:
            var item: Node = items[0] if frame == 0 else edit(file, items, viewport)
            var ticking: Array[Parallax2D] = []
            if options & 32:
                for node in items:
                    if node is Parallax2D and node.is_inside_tree() and node.is_processing_internal():
                        if frame > 0:
                            if node.get_process_delta_time() != 0.125:
                                push_error("unexpected parallax process delta")
                                quit(1)
                            node.notification(Node.NOTIFICATION_INTERNAL_PROCESS)
                        ticking.append(node)
            if options & 8:
                trace_camera(cameras, viewport, items, item, (options & 16) != 0)
                if frame == 0:
                    for value in names:
                        cameras.store_pascal_string(value)
            if options & 128:
                trace_controls(cameras, items)
            if options & 32768:
                trace_flows(cameras, items)
            if options & 65536:
                Styles.trace(cameras, items)
            if options & 131072:
                Styles.trace_flat(cameras, items)
            if options & 262144:
                Styles.trace_texture(cameras, items)
            if options & 524288:
                Styles.trace_themes(cameras, items)
            if options & 32:
                trace_parallax(cameras, items)
                # Suspend the automatic tick while waiting for frame_post_draw.
                for p in ticking:
                    p.set_process_internal(false)
            if options & 512:
                trace_sprites(cameras, items)
            if options & 1024:
                trace_sampling(cameras, items, viewport, (options & 2048) != 0)
            if options & 4096:
                trace_polygons(cameras, items)
            if options & 8192:
                trace_lines(cameras, items)
            if options & 16384:
                trace_resources(cameras, items)
            if options & 1048576:
                Instances.trace(cameras, items)
            if item is AnimatedSprite2D:
                trace(playback, item)
            for point in [Vector2.ZERO, Vector2.RIGHT, Vector2.DOWN, Vector2(5, -3)]:
                # A CanvasLayer has a local transform but no CanvasItem world.
                var world: Vector2
                if item is Control:
                    world = item.get_global_transform() * point
                else:
                    world = item.transform * point if item is CanvasLayer else item.to_global(point)
                output.store_float(world.x)
                output.store_float(world.y)
            var view := viewport.canvas_transform
            viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
            await RenderingServer.frame_post_draw
            if options & 16 and view != viewport.canvas_transform:
                push_error("camera advanced during readback")
                quit(1)
            var image := viewport.get_texture().get_image()
            image.convert(Image.FORMAT_RGBA8)
            output.store_buffer(image.get_data())
            for p in ticking:
                p.set_process_internal(true)
        # Drop mutable resources before the next load, retaining normal
        # path-based sharing within the scene.
        if options & (1024 | 16384 | 65536 | 524288 | 1048576):
            viewport.free()
        else:
            viewport.queue_free()
    output.close()
    playback.close()
    cameras.close()
    quit(0)
