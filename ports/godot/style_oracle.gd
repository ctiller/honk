extends RefCounted


static func key(node: Control) -> String:
    return "separator" if node is Separator else "panel"


static func style(node: Control) -> StyleBox:
    return node.get("theme_override_styles/" + key(node))


static func edit(node: Control, items: Array, op: int, a: int, b: int):
    if op == 159:
        if a == 0:
            node.remove_theme_stylebox_override(key(node))
        elif a == 1:
            var empty := StyleBoxEmpty.new()
            empty.content_margin_left = b * 0.25
            empty.content_margin_top = 0.5
            empty.content_margin_right = 1.5
            empty.content_margin_bottom = 2
            node.add_theme_stylebox_override(key(node), empty)
        else:
            var line := StyleBoxLine.new()
            line.vertical = a == 3
            line.thickness = b
            line.grow_begin = 1.5
            line.grow_end = -0.25
            line.color = Color(0.25, 0.5, 1, 0.5)
            node.add_theme_stylebox_override(key(node), line)
    elif op == 165:
        node.add_theme_stylebox_override(key(node), style(items[a]))
    else:
        var box := style(node)
        match op:
            160: box.set_content_margin(a, b * 0.25)
            161: (box as StyleBoxLine).thickness = a
            162:
                if a == 0:
                    (box as StyleBoxLine).grow_begin = b * 0.25
                else:
                    (box as StyleBoxLine).grow_end = b * 0.25
            163: (box as StyleBoxLine).color = Color(a * 0.25, 0.5, 1, b * 0.25)
            164: (box as StyleBoxLine).vertical = a != 0


static func trace(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return n is Panel or n is PanelContainer or n is Separator)
    var owners := {}
    out.store_32(nodes.size())
    for node in nodes:
        var box := style(node)
        var index := items.find(node)
        if box and not owners.has(box):
            owners[box] = index
        var line := box as StyleBoxLine
        out.store_32(index)
        out.store_32(owners.get(box, -1))
        out.store_32(4 if box is StyleBoxTexture else 3 if box is StyleBoxFlat else 2 if line else 1 if box else 0)
        out.store_32(line.thickness if line else 0)
        out.store_32(int(line.vertical) if line else 0)
        for side in 4:
            out.store_float(box.get_content_margin(side) if box else -1.0)
        var minimum := box.get_minimum_size() if box else Vector2.ZERO
        out.store_float(minimum.x)
        out.store_float(minimum.y)
        if line:
            for v in [line.color.r, line.color.g, line.color.b, line.color.a, line.grow_begin, line.grow_end]:
                out.store_float(v)
        else:
            for i in 6:
                out.store_float(0.0)


static func edit_flat(box: StyleBoxFlat, op: int, a: int, b: int):
    match op:
        166: box.set_border_width(a, b)
        167: box.set_corner_radius(a, b)
        168: box.set_expand_margin(a, b * 0.25)
        169: box.shadow_size = a
        170: box.shadow_offset = Vector2(a, b) * 0.25
        171: box.skew = Vector2(a, b) * 0.125
        172:
            box.anti_aliasing = a != 0
            box.anti_aliasing_size = b * 0.25
        173: box.corner_detail = a
        174: box.border_blend = a != 0
        175: box.draw_center = a != 0
        176: box.bg_color = Color(a * 0.25, 0.25, 0.5, b * 0.25)
        177: box.border_color = Color(0.75, a * 0.25, 0, b * 0.25)
        178: box.shadow_color = Color(0.25, 0, a * 0.25, b * 0.25)


static func trace_flat(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return (n is Panel or n is PanelContainer or n is Separator) and style(n) is StyleBoxFlat)
    out.store_32(nodes.size())
    for node in nodes:
        var box := style(node) as StyleBoxFlat
        out.store_32(items.find(node))
        for v in [box.bg_color.r, box.bg_color.g, box.bg_color.b, box.bg_color.a]:
            out.store_float(v)
        out.store_32(int(box.draw_center))
        out.store_float(box.skew.x)
        out.store_float(box.skew.y)
        for i in 4:
            out.store_32(box.get_border_width(i))
        for v in [box.border_color.r, box.border_color.g, box.border_color.b, box.border_color.a]:
            out.store_float(v)
        out.store_32(int(box.border_blend))
        for i in 4:
            out.store_32(box.get_corner_radius(i))
        out.store_32(box.corner_detail)
        for i in 4:
            out.store_float(box.get_expand_margin(i))
        for v in [box.shadow_color.r, box.shadow_color.g, box.shadow_color.b, box.shadow_color.a]:
            out.store_float(v)
        out.store_32(box.shadow_size)
        out.store_float(box.shadow_offset.x)
        out.store_float(box.shadow_offset.y)
        out.store_32(int(box.anti_aliasing))
        out.store_float(box.anti_aliasing_size)


static func edit_texture(box: StyleBoxTexture, items: Array, op: int, a: int, b: int):
    match op:
        179: box.set_texture_margin(a, b * 0.25)
        180: box.set_expand_margin(a, b * 0.25)
        181:
            box.axis_stretch_horizontal = a
            box.axis_stretch_vertical = b
        182: box.draw_center = a != 0
        183: box.modulate_color = Color(a * 0.25, 0.5, 0.75, b * 0.25)
        184: box.region_rect = Rect2(Vector2(a, b) * 0.25, box.region_rect.size)
        185: box.region_rect = Rect2(box.region_rect.position, Vector2(a, b) * 0.25)
        186: box.texture = (style(items[a]) as StyleBoxTexture).texture if a >= 0 else null


static func trace_texture(out: FileAccess, items: Array):
    var nodes := items.filter(func(n): return (n is Panel or n is PanelContainer or n is Separator) and style(n) is StyleBoxTexture)
    var owners := {}
    out.store_32(nodes.size())
    for node in nodes:
        var box := style(node) as StyleBoxTexture
        var index := items.find(node)
        if box.texture and not owners.has(box.texture):
            owners[box.texture] = index
        out.store_32(index)
        out.store_32(owners.get(box.texture, -1))
        for i in 4:
            out.store_float(box.get_texture_margin(i))
        for i in 4:
            out.store_float(box.get_expand_margin(i))
        out.store_32(box.axis_stretch_horizontal)
        out.store_32(box.axis_stretch_vertical)
        out.store_32(int(box.draw_center))
        var r := box.region_rect
        var c := box.modulate_color
        for v in [r.position.x, r.position.y, r.size.x, r.size.y, c.r, c.g, c.b, c.a]:
            out.store_float(v)


static func edit_theme(node: Control, items: Array, op: int, a: int, b: int):
    match op:
        187: node.theme = items[a].theme if a >= 0 else null
        188: node.theme_type_variation = ["", "Accent", "Subtle"][a]
        189:
            var type_name = ["BoxContainer", "MarginContainer", "GridContainer", "Separator", "FlowContainer"][a]
            var constant = ["separation", "margin_left", "v_separation", "separation", "h_separation"][a]
            node.theme.set_constant(constant, type_name, b)
        190: node.theme.set_stylebox("panel", "Control", style(items[a]))


static func trace_themes(out: FileAccess, items: Array):
    var controls := items.filter(func(n): return n is Control)
    var themes := {}
    var styles := {}
    var defaults := ThemeDB.get_default_theme()
    out.store_32(controls.size())
    for node in controls:
        var index := items.find(node)
        if node.theme and not themes.has(node.theme):
            themes[node.theme] = index
        var box: StyleBox
        var overridden := false
        if node is Panel or node is PanelContainer or node is Separator:
            box = node.get_theme_stylebox(key(node))
            overridden = node.has_theme_stylebox_override(key(node))
            if box == defaults.get_stylebox(key(node), node.get_class()):
                box = null
            if box and not styles.has(box):
                styles[box] = index
        out.store_32(index)
        out.store_32(themes.get(node.theme, -1))
        out.store_32(styles.get(box, -1))
        out.store_32(int(overridden))
        var keys := []
        if node is Separator or node is BoxContainer:
            keys = ["separation"]
        elif node is MarginContainer:
            keys = ["margin_left", "margin_top", "margin_right", "margin_bottom"]
        elif node is GridContainer or node is FlowContainer:
            keys = ["h_separation", "v_separation"]
        for i in 4:
            out.store_32(node.get_theme_constant(keys[i]) if i < keys.size() else 0)
