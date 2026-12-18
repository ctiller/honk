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
        out.store_32(2 if line else 1 if box else 0)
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
