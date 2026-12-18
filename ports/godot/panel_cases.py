"""Default Panel and PanelContainer drawing, child fitting and live edits."""
import struct

if __package__:
    from .panel_layout_cases import TRACK_CASES, add_tracks, track_bounds, track_count, write_tracks
else:
    from panel_layout_cases import TRACK_CASES, add_tracks, track_bounds, track_count, write_tracks

PANELS = {
    "plain": (12, 12, ""),
    "short": (3, 9, ""),
    "fractional": (5.5, 4.5, ""),
    "clipped": (14.75, 21.5, "clip_contents=true"),
    "snapped": (13.25, 10.5, ""),
    "rotated": (18, 21, "rotation=0.25\nscale=Vector2(0.75,1.25)"),
    "tinted": (20, 16, "self_modulate=Color(0.5,1,0.25,0.75)"),
}


def write_panels(work):
    write_tracks(work)
    write_cached(work)
    write_nested(work)
    write_limits(work)
    for variant, leaf in (("cap", "ColorRect"), ("margins", "MarginContainer")):
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="CenterContainer" parent="."]
custom_minimum_size=Vector2(4,4)
offset_right=13
offset_bottom=12
[node name="Leaf" type="{leaf}" parent="Parent"]
custom_minimum_size=Vector2(7,6)
"""
        if variant == "margins":
            scene += "theme_override_constants/margin_left=10\ntheme_override_constants/margin_bottom=8\n"
        (work / f"panel-center-{variant}.tscn").write_text(scene, encoding="utf-8")
        if variant == "margins":
            (work / "panel-center-theme.tscn").write_text(scene.replace("margin_left=10", "margin_left=16"), encoding="utf-8")
        else:
            (work / "panel-query.tscn").write_text(scene.replace("CenterContainer", "PanelContainer"), encoding="utf-8")
    for kind in REMOVAL:
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
custom_minimum_size=Vector2(3,4)
offset_right=13
offset_bottom=11
[node name="Leaf" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(7,6)
"""
        (work / f"panel-{kind}-removal.tscn").write_text(scene, encoding="utf-8")
    for kind in ("Panel", "PanelContainer"):
        for variant, (width, height, props) in PANELS.items():
            scene = f"""[gd_scene format=3]
[node name="Background" type="{kind}"]
offset_left=3
offset_top=4
offset_right={3 + width}
offset_bottom={4 + height}
{props}
"""
            (work / f"panel-{kind}-{variant}.tscn").write_text(scene, encoding="utf-8")
        scene = f"""[gd_scene format=3]
[node name="Parent" type="{kind}"]
offset_left=2
offset_top=3
offset_right=24.75
offset_bottom=21.5
[node name="Left" type="ColorRect" parent="."]
custom_minimum_size=Vector2(5,4)
size_flags_horizontal=0
size_flags_vertical=4
color=Color(0,1,0,1)
[node name="Right" type="ColorRect" parent="."]
custom_minimum_size=Vector2(3,5)
size_flags_horizontal=8
size_flags_vertical=8
color=Color(1,0,0,1)
[node name="Line" type="HSeparator" parent="."]
size_flags_vertical=0
"""
        (work / f"panel-{kind}-children.tscn").write_text(scene, encoding="utf-8")


def add_panels(camera):
    add_tracks(camera)
    add_cached(camera)
    add_nested(camera)
    add_limits(camera)
    wait = ("wait", 0, 0, 0)
    for variant, kind, edit in (("theme", "CenterContainer", ("margin", 2, 0, 23)),
                                ("query", "PanelContainer", ("minimum", 2, 15, 8))):
        edits = [wait, ("visible", 1, 0, 0), wait, ("minimum", 2, 10, 9), wait,
                 ("remove", 1, 0, 0), edit, ("size", 1, 1, 1), ("minimum", 2, 20, 4),
                 ("size", 2, 1, 1), ("add", 1, 0, 0), ("visible", 1, 1, 0), wait]
        camera(f"panel {kind} {variant}", 128, edits, "panel-center-theme" if variant == "theme" else "panel-query")
    for variant, width, height in (("cap", 14, 11), ("margins", 3, 2)):
        edit = ("maximum", 2, 5, 4) if variant == "cap" else wait
        edits = [wait, ("visible", 1, 0, 0), ("minimum", 2, width, height),
                 ("remove", 1, 0, 0), edit, ("size", 1, 1, 1), ("add", 1, 0, 0),
                 ("visible", 1, 1, 0), wait]
        camera(f"panel CenterContainer {variant}", 128, edits, f"panel-center-{variant}")
    removal = [wait, ("remove", 1, 0, 0), ("remove", 2, 1, 0), ("size", 1, 1, 1),
               ("add", 1, 0, 0), wait, ("add", 2, 1, 0), wait]
    for kind in REMOVAL:
        camera(f"panel {kind} removal", 128, removal, f"panel-{kind}-removal")
    edits = [wait, ("size", 0, 10, 10), wait, ("size", 0, 1, 12), wait,
             ("size", 0, 0, 0), wait, ("size", 0, 16, 17), wait,
             ("visible", 0, 0, 0), wait, ("size", 0, 2, 2), wait, ("visible", 0, 1, 0), wait]
    nested = [wait, ("direction", 0, 3, 0), wait, ("size", 0, 1, 1), wait,
              ("minimum", 1, 13, 8), wait, ("visible", 1, 0, 0), wait,
              ("separation", 3, 11, 0), wait, ("visible", 1, 1, 0), wait,
              ("size", 0, 17, 15), wait]
    for kind in ("Panel", "PanelContainer"):
        for variant in PANELS:
            flags = 128 | (259 if variant == "snapped" else 0)
            camera(f"panel {kind} {variant}", flags, edits, f"panel-{kind}-{variant}")
        camera(f"panel {kind} children", 128, nested, f"panel-{kind}-children")

CACHED = ("Control", "ColorRect", "Panel", "PanelContainer")
REMOVAL = {"PanelContainer": 143, "MarginContainer": 143, "CenterContainer": 42,
           "HBoxContainer": 77, "GridContainer": 42, "HFlowContainer": 42}


def write_cached(work):
    for kind in CACHED:
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Child" type="{kind}" parent="."]
custom_minimum_size=Vector2(5,3)
offset_right=7
offset_bottom=6
"""
        (work / f"panel-{kind}-cached.tscn").write_text(scene, encoding="utf-8")


def add_cached(camera):
    edits = [("remove", 1, 0, 0), ("minimum", 1, 11, 11), ("size", 1, 1, 1),
             ("add", 1, 0, 0), ("minimum", 1, 0, 0), ("wait", 0, 0, 0), ("wait", 0, 0, 0)]
    for kind in CACHED:
        camera(f"panel {kind} cached", 128, edits, f"panel-{kind}-cached")


def check_cached(name, data, image, kind, step):
    if len(data) != 200 or struct.unpack_from("<II", data, 68) != (2, 0):
        raise AssertionError(f"missing detached controls in {name}")
    child = struct.unpack_from("<II14f", data, 136)
    # The detached size setter keeps the old minimum in the offsets.
    # Entry applies the new minimum until the deferred reset.
    stored = (7, 6) if step < 3 else (5, 3)
    size = (11, 11) if step in (4, 5) else stored
    if child[0] != 1 or child[4:6] != size or (child[13], child[15]) != stored:
        raise AssertionError(f"wrong cached minimum in {name}")
    if kind == "Control" or 1 <= step <= 3:
        if any(image):
            raise AssertionError(f"unexpected drawing in {name}")
        return
    # Resetting the minimum changes the drawing before the next size read.
    width, height = (11, 11) if step == 4 else stored
    corners = 4 if kind != "ColorRect" and height >= 6 else 0
    if sum(bool(a) for a in image[3::4]) != width * height - corners:
        raise AssertionError(f"wrong child coverage in {name}")


GAPS = {"HBoxContainer": (260, 104), "VBoxContainer": (308, 112), "GridContainer": (104, 104)}
AXES = {
    # Cached minimum, fresh minimum after a hidden child edit, coverage.
    "BoxContainer": ((15, 7), (9, 10), (198, 165, 54)),
    "GridContainer": ((6, 15), (19, 4), (66, 77, 60)),
    "FlowContainer": ((6, 7), (7, 4), (77, 59, 42)),
}


def write_limits(work):
    for kind in ("GridContainer", "VBoxContainer"):
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
offset_right=21
offset_bottom=17
custom_minimum_size=Vector2(2,2)
custom_maximum_size=Vector2(17,14)
[node name="First" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(9,5)
[node name="Second" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(3,5)
"""
        (work / f"panel-{kind}-share.tscn").write_text(scene, encoding="utf-8")
    for kind in AXES:
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
offset_right=21
offset_bottom=18
[node name="First" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(5,7)
[node name="Second" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(6,4)
"""
        (work / f"panel-{kind}-axis.tscn").write_text(scene, encoding="utf-8")
    for kind in GAPS:
        columns = "columns=2" if kind == "GridContainer" else ""
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
offset_right=22
offset_bottom=20
custom_minimum_size=Vector2(1,1)
{columns}
[node name="First" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(5,6)
[node name="Second" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(8,8)
"""
        (work / f"panel-{kind}-gap.tscn").write_text(scene, encoding="utf-8")
    scene = """[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="MarginContainer" parent="."]
custom_minimum_size=Vector2(3,2)
offset_right=11
offset_bottom=12
[node name="Leaf" type="MarginContainer" parent="Parent"]
custom_minimum_size=Vector2(8,7)
theme_override_constants/margin_left=5
"""
    (work / "panel-limit.tscn").write_text(scene, encoding="utf-8")


def add_limits(camera):
    wait = ("wait", 0, 0, 0)
    for kind in ("GridContainer", "VBoxContainer"):
        for variant, before, after in (("share", ("direction", 2, 3, 0), ("maximum", 3, 6, 4)),
                                       ("retain", ("visible", 1, 0, 0), ("minimum", 3, 8, 9)),
                                       ("ancestor", ("visible", 0, 0, 0), ("minimum", 3, 8, 9))):
            edits = [wait, before, ("remove", 1, 0, 0), after, ("size", 1, 1, 1),
                     ("add", 1, 0, 0), wait]
            if variant == "ancestor":
                edits.extend([("visible", 0, 1, 0), wait])
            camera(f"panel {kind} {variant}", 128, edits, f"panel-{kind}-share")
    for kind in AXES:
        axis = ("columns", 1, 2, 0) if kind == "GridContainer" else ("vertical", 1, 1, 0)
        edits = [("remove", 1, 0, 0), axis, ("size", 1, 1, 1),
                 ("add", 1, 0, 0), ("visible", 1, 1, 0), wait]
        invalidate = [("visible", 1, 0, 0), wait, ("minimum", 2, 9, 2), wait]
        path = f"panel-{kind}-axis"
        camera(f"panel {kind} axis", 128, [wait, *edits], path)
        camera(f"panel {kind} fresh", 128, [wait, *invalidate, *edits], path)
    for kind in GAPS:
        gap = ("grid-gap", 1, 0, 11) if kind == "GridContainer" else ("separation", 1, 11, 0)
        edits = [wait, ("visible", 1, 0, 0), wait, ("remove", 1, 0, 0), gap,
                 ("size", 1, 1, 1), ("add", 1, 0, 0), wait, ("visible", 1, 1, 0), wait]
        camera(f"panel {kind} gap", 128, edits, f"panel-{kind}-gap")
    edits = [wait, ("visible", 1, 0, 0), wait, ("maximum", 1, 7, 7), ("remove", 1, 0, 0),
             ("maximum", 2, 4, 4), ("size", 1, 1, 1), ("minimum", 2, 5, 5),
             ("size", 2, 1, 1), ("add", 1, 0, 0), wait, ("visible", 1, 1, 0), wait]
    camera("panel MarginContainer limit", 128, edits, "panel-limit")


ANCESTORS = {"Control": "GridContainer", "ColorRect": "GridContainer", "Panel": "FlowContainer", "PanelContainer": "GridContainer"}


def write_nested(work):
    for kind, child in ANCESTORS.items():
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
offset_right=20.25
offset_bottom=15.75
custom_minimum_size=Vector2(4,4)
visible=false
[node name="Inner" type="{child}" parent="Parent"]
custom_minimum_size=Vector2(6,5)
"""
        if kind.startswith("Panel"):
            scene += """[node name="Leaf" type="ColorRect" parent="Parent/Inner"]
custom_minimum_size=Vector2(9,7)
"""
        (work / f"panel-{kind}-up.tscn").write_text(scene, encoding="utf-8")
    for kind in ("GridContainer", "FlowContainer", "PanelContainer"):
        hidden = "" if kind == "PanelContainer" else "visible=false"
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
{hidden}
offset_right=19
offset_bottom=13
custom_minimum_size=Vector2(5,4)
"""
        if kind == "PanelContainer":
            scene += """[node name="Inner" type="PanelContainer" parent="Parent"]
custom_minimum_size=Vector2(8,6)
[node name="Leaf" type="ColorRect" parent="Parent/Inner"]
custom_minimum_size=Vector2(3,4)
"""
        elif kind == "FlowContainer":
            scene += """[node name="Leaf" type="ColorRect" parent="Parent"]
custom_minimum_size=Vector2(8,6)
"""
        (work / f"panel-{kind}-entry.tscn").write_text(scene, encoding="utf-8")
    for kind in ("ColorRect", "Panel", "PanelContainer"):
        child = "ColorRect" if kind == "PanelContainer" else "Control"
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
custom_minimum_size=Vector2(4,4)
offset_right=13
offset_bottom=11
[node name="Leaf" type="{child}" parent="Parent"]
custom_minimum_size=Vector2(8,6)
"""
        (work / f"panel-{kind}-nested.tscn").write_text(scene, encoding="utf-8")


def add_nested(camera):
    wait = ("wait", 0, 0, 0)
    for kind in ANCESTORS:
        change = [("minimum", 3, 12, 8)] if kind.startswith("Panel") else []
        edits = [wait, *change, ("remove", 1, 0, 0), ("minimum", 1, 14, 7),
                 ("size", 1, 1, 1), ("add", 1, 0, 0), ("visible", 1, 1, 0), wait]
        if kind == "ColorRect":
            edits.extend([("minimum", 1, 0, 0), wait])
        camera(f"panel {kind} up", 128, edits, f"panel-{kind}-up")
    for kind in ("GridContainer", "FlowContainer"):
        edits = [("remove", 1, 0, 0), ("minimum", 1, 16, 14), ("size", 1, 1, 1),
                 ("add", 1, 0, 0), ("visible", 1, 1, 0), ("minimum", 1, 0, 0), wait]
        camera(f"panel {kind} entry", 128, edits, f"panel-{kind}-entry")
    edits = [("visible", 2, 0, 0), ("minimum", 3, 11, 10), ("remove", 1, 0, 0),
             ("minimum", 1, 13, 10), ("size", 1, 1, 1), ("add", 1, 0, 0),
             wait, ("visible", 2, 1, 0), wait]
    camera("panel PanelContainer chain", 128, edits, "panel-PanelContainer-entry")
    for kind in ("ColorRect", "Panel"):
        for edit in [("visible", 2, 0, 0), ("maximum", 2, 10, 9)]:
            edits = [edit, ("remove", 1, 0, 0), ("minimum", 1, 12, 12),
                     ("size", 1, 12, 12), ("minimum", 1, 4, 4), ("size", 1, 1, 1),
                     ("add", 1, 0, 0), wait]
            camera(f"panel {kind} {edit[0]}", 128, edits, f"panel-{kind}-nested")
    edits = [wait, ("visible", 1, 0, 0), wait, ("minimum", 2, 10, 9), wait,
             ("remove", 1, 0, 0), ("minimum", 2, 14, 7), ("minimum", 1, 12, 12),
             ("size", 1, 1, 1), ("add", 1, 0, 0), wait, ("visible", 1, 1, 0), wait]
    camera("panel PanelContainer hidden", 128, edits, "panel-PanelContainer-nested")


def check_nested(name, data, image, kind, variant, step):
    rows = list(struct.iter_unpack("<II14f", data[72:]))
    expected = 4 if variant in ("gap", "axis", "fresh", "chain", "share", "retain", "ancestor") else 3
    if variant == "entry" and kind == "GridContainer":
        expected = 2
    if variant == "up" and kind.startswith("Panel"):
        expected = 4
    if variant in TRACK_CASES:
        expected = track_count(variant)
    if struct.unpack_from("<I", data, 68)[0] != expected or [r[0] for r in rows] != list(range(expected)):
        raise AssertionError(f"missing nested controls in {name}")
    stored = None
    if variant in TRACK_CASES:
        size, stored, covered = track_bounds(name, rows, kind, variant, step)
    elif variant == "up":
        # A hidden grid or flow invalidates its ancestors on its first
        # sort. Even a plain Control must read the new detached minimum.
        read = 5 if kind.startswith("Panel") else 4
        size = (20.25, 15.75) if step < read else (14, 8 if kind == "PanelContainer" else 7)
        covered = 0 if step < read + 2 else {"Control": 0, "ColorRect": 98, "Panel": 108, "PanelContainer": 110}[kind]
    elif variant in ("share", "retain", "ancestor"):
        # The second child keeps five pixels of the old height until
        # the next live notification. A hidden reentry still uses it.
        hidden = variant != "share"
        stored = (21, 17) if step < 5 else (9, 14)
        size = (17, 14) if step < 5 else stored
        width = 9 if kind == "GridContainer" else 17
        covered = width * 10 if step < (2 if hidden else 3) else 0
        if step >= 6:
            if not hidden:
                covered = 69
            child = (width, 5) if hidden else (6, 4)
            if step >= 8:
                # Showing restores the full maximum immediately. The
                # deferred sort shares it before drawing this frame.
                child = (width, 9) if step == 8 else (9, 5)
                covered = 90
            if rows[3][4:6] != child:
                raise AssertionError(f"wrong inherited limit in {name}")
    elif variant == "entry":
        # A hidden grid or flow starts with an invalid minimum.
        size = (19, 13) if step < 3 else (16, 14)
        covered = 48 if step >= 5 and kind == "FlowContainer" else 0
    elif variant == "chain":
        # The inner panel is already invalid. Editing its child leaves
        # the outer panel's cached minimum and resulting offsets intact.
        stored = (19, 13) if step < 5 else (5, 4)
        size = stored if step < 6 else (13, 10)
        covered = [247, 243, 243, 0, 0, 0, 126, 126, 130, 130][step]
    elif variant in ("axis", "fresh"):
        # A detached orientation or column change preserves a valid
        # cache. A stale cache measures the children on the new axis.
        old, new, (initial, fitted, resized) = AXES[kind]
        fresh = variant == "fresh"
        read = 8 if fresh else 4
        show = 10 if fresh else 5
        stored = (21, 18) if step < read else new if fresh else old
        size = stored
        if kind == "FlowContainer":
            if not fresh and step == 5:
                size = (7, 7)
            elif step > show:
                size = (19, 4) if fresh else (15, 7)
        elif not fresh and step >= show:
            size = (15, 15)
        covered = initial if step < 2 else 0 if step < show else resized if fresh else fitted
    elif variant == "gap":
        # Separation changes on reentry. The offsets record the size
        # requested under the old theme while outside the tree.
        vertical = kind == "VBoxContainer"
        old = (8, 18) if vertical else (17, 8)
        new = (8, 25) if vertical else (24, 8)
        stored = (22, 20) if step < 6 else old
        size = stored if step < 7 else new
        start, end = GAPS[kind]
        covered = start if step < 2 else 0 if step < 9 else end
    elif variant == "limit":
        size = (11, 12) if step < 7 else (7, 7)
        covered = 0
    elif variant in ("theme", "query"):
        # Reading the parent also caches the child's current minimum.
        # The new themed margin applies on entry, leaving offsets intact.
        themed = variant == "theme"
        initial = (16, 12) if themed else (13, 12)
        cached = (16, 9) if themed else (15, 8)
        entered = (23, 9) if themed else (20, 8)
        size = initial if step < 8 else cached if step < 11 else entered
        stored = (13, 12) if step < 8 else cached
        if step == 10 and rows[2][4:6] != cached:
            raise AssertionError(f"wrong child minimum after parent query in {name}")
        covered = 0 if themed or 2 <= step < 12 else 156 if step < 2 else 160
    elif variant in ("cap", "margins"):
        # The detached read still sees the old maximum and themed
        # margins. The new maximum constrains the child on reentry.
        capped = variant == "cap"
        bound = (14, 11) if capped else (10, 8)
        size = (13, 12) if step < 6 else bound
        covered = [42, 42, 0, 0, 0, 0, 0, 0, 20, 20][step] if capped else 0
        fitted = (4, 3, 5, 4) if capped else (0, 0, 10, 8)
        if step == 9 and rows[2][2:6] != fitted:
            raise AssertionError(f"wrong centered child in {name}")
    elif variant == "removal":
        # Removing the only child outside the tree preserves the cached
        # minimum. The next size setter uses it to write the offsets.
        size = (13, 11) if step < 4 else (7, 6)
        empty = 38 if kind == "PanelContainer" else 0
        covered = [REMOVAL[kind], REMOVAL[kind], 0, 0, 0, empty, empty, 42, 42][step]
    elif kind == "PanelContainer":
        # A hidden minimum edit leaves an invalid cache. First read
        # combines the detached child's width with the parent's height.
        size = (13, 11) if step < 9 else (14, 12)
        covered = 143 if step < 2 else 0 if step < 12 else 168
    else:
        # Only a container listens for child visibility and maximum
        # changes. Ordinary parents keep their cached four-pixel bound.
        size = (13, 11) if step < 4 else (12, 12) if step < 6 else (4, 4)
        initial = 139 if kind == "Panel" else 143
        covered = initial if step < 2 else 0 if step < 7 else 16
    parent = rows[1]
    if stored is None:
        stored = size
    if parent[4:6] != size or (parent[13], parent[15]) != stored:
        raise AssertionError(f"wrong nested parent bounds in {name}")
    if sum(bool(a) for a in image[3::4]) != covered:
        raise AssertionError(f"wrong nested coverage in {name}")


def check_children(name, data, kind, step):
    if len(data) != 328 or struct.unpack_from("<I", data, 68) != (4,):
        raise AssertionError(f"missing children in {name}")
    rows = list(struct.iter_unpack("<II14f", data[72:]))
    if [r[0] for r in rows] != [0, 1, 2, 3]:
        raise AssertionError(f"wrong child order in {name}")
    if step % 2:
        parent, left, right, line = rows
        if kind == "Panel":
            if any(row[3] != 0 for row in rows[1:]) or line[4] != 3:
                raise AssertionError(f"plain panel sorted children in {name}")
            return
        # Only visible children contribute to the minimum and affect
        # the available rectangle. The fractional span survives sorting.
        sizes = [(22.75, 18.5), (22.75, 18.5), (5, 5), (13, 8),
                 (5, 5), (5, 11), (13, 11), (17, 15)]
        w, h = sizes[step // 2]
        if parent[4:6] != (w, h) or line[2:5] != (0, 0, w):
            raise AssertionError(f"wrong panel bounds in {name}")
        if right[2:4] != (w - 3 if step == 1 else 0, h - 5):
            raise AssertionError(f"wrong end alignment in {name}")
        if step not in (9, 11):
            x = 0 if step == 1 else w - left[4]
            if left[2:4] != (x, (h - left[5]) // 2):
                raise AssertionError(f"wrong center alignment in {name}")


def check_panels(frames, views, ref, stride):
    for i, name in enumerate(frames):
        if not name.startswith("camera panel "):
            continue
        _, _, kind, variant, *action = name.split()
        step = int(action[0]) if action else 0
        data = views[name]
        if variant in TRACK_CASES or variant in (
                       "visible", "maximum", "hidden", "removal", "cap", "margins",
                       "theme", "query", "gap", "limit", "axis", "fresh", "entry", "chain", "share", "retain", "ancestor", "up"):
            check_nested(name, data, ref[i * stride + 32:(i + 1) * stride], kind, variant, step)
            continue
        if variant == "cached":
            check_cached(name, data, ref[i * stride + 32:(i + 1) * stride], kind, step)
            continue
        if variant == "children":
            check_children(name, data, kind, step)
            continue
        if len(data) != 136 or struct.unpack_from("<II", data, 68) != (1, 0):
            raise AssertionError(f"missing panel in {name}")
        sizes = [PANELS[variant][:2], (10, 10), (1, 12), (0, 0),
                 (16, 17), (16, 17), (2, 2), (2, 2)]
        if struct.unpack_from("<4f", data, 80) != (3, 4, *sizes[step // 2]):
            raise AssertionError(f"unexpected panel rectangle in {name}")
        image = ref[i * stride + 32:(i + 1) * stride]
        if step in (6, 7) or 10 <= step < 14:
            if any(image):
                raise AssertionError(f"empty or hidden panel drew in {name}")
            continue
        alpha = image[3::4]
        initial = {"plain": 140, "short": 27, "fractional": 27, "clipped": 325,
                   "snapped": 144, "rotated": 348, "tinted": 316}
        covered = [initial[variant], 96, 12, 0, 268, 0, 0, 4]
        if variant == "snapped":
            covered = [144, 104, 23, 0, 289, 0, 0, 4]
        elif variant == "rotated":
            covered = [348, 104, 22, 0, 261, 0, 0, 7]
        if len(alpha) - alpha.count(0) != covered[step // 2]:
            raise AssertionError(f"wrong panel coverage in {name}")
        if variant == "plain" and step < 2:
            # The default radius is three. The contour leaves only the
            # corner pixels clear, with two intermediate alpha values.
            if list(alpha[4 * 32 + 3:4 * 32 + 7]) != [0, 85, 141, 153]:
                raise AssertionError(f"wrong corner ramp in {name}")
            center = 4 * (8 * 32 + 8)
            if alpha.count(153) != 124 or image[center:center + 4] != bytes((15, 15, 15, 153)):
                raise AssertionError(f"wrong panel interior in {name}")
        if variant == "short" and step < 2 and alpha.count(87) != 4:
            raise AssertionError(f"unscaled radius in {name}")
        if variant == "tinted" and step < 2 and max(alpha) != 115:
            raise AssertionError(f"wrong panel tint in {name}")
