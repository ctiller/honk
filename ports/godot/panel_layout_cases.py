"""Deferred minimum and desired size reads around grids and flows in panels."""


TRACKS = {"grid": "GridContainer", "flow": "FlowContainer"}
SHOW_TRACK = [("visible", 1, 0, 0), ("visible", 1, 1, 0)]
TRACK_EDITS = {
    "masked": ("CenterContainer", "grid", [("minimum", 1, 1, 1)]),
    "bound": ("PanelContainer", "grid", [("maximum", 1, 14, 11)]),
    "resize": ("PanelContainer", "empty-flow", [("maximum", 1, 14, 11)]),
    "again": ("CenterContainer", "flow", [("remove", 1, 0, 0), ("add", 1, 0, 0)]),
    "restore": ("Control", "grid", SHOW_TRACK),
    "shown": ("CenterContainer", "empty-grid", SHOW_TRACK),
    "populated": ("CenterContainer", "grid", SHOW_TRACK),
}
HIDE_TRACKS = {
    "hide-grid": ("HBoxContainer", "PanelContainer", "GridContainer"),
    "hide-flow": ("MarginContainer", "PanelContainer"),
    "hide-sized": ("PanelContainer",),
}
START_HIDDEN = {"CenterContainer": "GridContainer", "PanelContainer": "FlowContainer"}
TRACK_CASES = ("wrap", "single", "asleep", "turn", "leaf", "grid", "flow", "empty-grid", "empty-flow", "hidden-flow", "other-grid", "rtl-grid",
               *TRACK_EDITS, *HIDE_TRACKS)


def track_count(variant):
    if variant in HIDE_TRACKS or variant == "wrap":
        return 5
    if variant in TRACK_EDITS:
        return 3 if TRACK_EDITS[variant][1].startswith("empty-") else 4
    if variant in TRACKS or variant in ("hidden-flow", "rtl-grid", "leaf", "single"):
        return 4
    return 3


def write_tracks(work):
    for kind in ("PanelContainer", "MarginContainer"):
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Outer" type="{kind}" parent="."]
offset_right=18
offset_bottom=17
[node name="Inner" type="FlowContainer" parent="Outer"]
[node name="A" type="ColorRect" parent="Outer/Inner"]
custom_minimum_size=Vector2(9,5)
"""
        (work / f"panel-{kind}-single.tscn").write_text(scene, encoding="utf-8")
        scene += '[node name="B" type="ColorRect" parent="Outer/Inner"]\ncustom_minimum_size=Vector2(3,5)\n'
        (work / f"panel-{kind}-wrap.tscn").write_text(scene, encoding="utf-8")

    for kind, child in START_HIDDEN.items():
        scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
custom_minimum_size=Vector2(3,4)
offset_right=18
offset_bottom=19
[node name="Inner" type="{child}" parent="Parent"]
visible=false
custom_minimum_size=Vector2(5,6)
"""
        (work / f"panel-{kind}-asleep.tscn").write_text(scene, encoding="utf-8")
        scene += '[node name="Leaf" type="ColorRect" parent="Parent/Inner"]\ncustom_minimum_size=Vector2(7,5)\n'
        (work / f"panel-{kind}-leaf.tscn").write_text(scene, encoding="utf-8")
    for variant, parents in HIDE_TRACKS.items():
        child = "FlowContainer" if variant == "hide-flow" else "GridContainer"
        for kind in parents:
            scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
custom_minimum_size=Vector2(3,3)
offset_right=19
offset_bottom=14
[node name="Inner" type="{child}" parent="Parent"]
custom_minimum_size=Vector2(4,3)
[node name="A" type="ColorRect" parent="Parent/Inner"]
custom_minimum_size=Vector2(7,5)
[node name="B" type="ColorRect" parent="Parent/Inner"]
custom_minimum_size=Vector2(5,6)
"""
            (work / f"panel-{kind}-{variant}.tscn").write_text(scene, encoding="utf-8")
    for kind in ("CenterContainer", "PanelContainer"):
        for variant, child in TRACKS.items():
            scene = f"""[gd_scene format=3]
[node name="Root" type="Control"]
[node name="Parent" type="{kind}" parent="."]
custom_minimum_size=Vector2(3,2)
offset_right=18
offset_bottom=14
[node name="Inner" type="{child}" parent="Parent"]
custom_minimum_size=Vector2(8,7)
"""
            (work / f"panel-{kind}-empty-{variant}.tscn").write_text(scene, encoding="utf-8")
            if kind == "CenterContainer" and variant == "grid":
                non_gui = scene + '[node name="Leaf" type="Node2D" parent="Parent/Inner"]\n'
                (work / "panel-other-grid.tscn").write_text(non_gui, encoding="utf-8")
            scene += """[node name="Leaf" type="ColorRect" parent="Parent/Inner"]
custom_minimum_size=Vector2(5,4)
"""
            (work / f"panel-{kind}-{variant}.tscn").write_text(scene, encoding="utf-8")
            if kind == "CenterContainer" and variant == "flow":
                (work / "panel-hidden-flow.tscn").write_text(scene + "visible=false\n", encoding="utf-8")
            if kind == "CenterContainer" and variant == "grid":
                plain = scene.replace('"CenterContainer"', '"Control"')
                (work / "panel-Control-grid.tscn").write_text(plain, encoding="utf-8")


def add_tracks(camera):
    wait = ("wait", 0, 0, 0)
    reenter = [("remove", 1, 0, 0), ("minimum", 3, 20, 12), ("size", 1, 1, 1),
               ("maximum", 2, 4, 4), ("add", 1, 0, 0), wait]
    for kind in ("PanelContainer", "MarginContainer"):
        for variant in ("single", "wrap"):
            camera(f"panel {kind} {variant}", 128, reenter, f"panel-{kind}-{variant}")
    detach = [("remove", 1, 0, 0), ("minimum", 1, 9, 8), ("size", 1, 1, 1),
              ("add", 1, 0, 0), ("minimum", 1, 0, 0), wait]
    for kind in START_HIDDEN:
        camera(f"panel {kind} asleep", 128, detach, f"panel-{kind}-asleep")
        for variant in ("turn", "leaf"):
            path = "asleep" if variant == "turn" else "leaf"
            camera(f"panel {kind} {variant}", 128, [("direction", 1, 3, 0), *detach], f"panel-{kind}-{path}")
    edits = [wait, ("remove", 1, 0, 0), ("minimum", 1, 15, 12), ("size", 1, 1, 1),
             ("add", 1, 0, 0), wait, ("minimum", 1, 0, 0), wait]
    for kind in ("CenterContainer", "PanelContainer"):
        for variant in TRACKS:
            for name in (variant, f"empty-{variant}"):
                camera(f"panel {kind} {name}", 128, edits, f"panel-{kind}-{name}")
    camera("panel CenterContainer other-grid", 128, edits, "panel-other-grid")
    camera("panel CenterContainer hidden-flow", 128, edits, "panel-hidden-flow")
    mirrored = [wait, ("direction", 1, 3, 0), *edits[1:]]
    camera("panel CenterContainer rtl-grid", 128, mirrored, "panel-CenterContainer-grid")
    for variant, (kind, child, before) in TRACK_EDITS.items():
        camera(f"panel {kind} {variant}", 128, [wait, *before, *edits[1:]], f"panel-{kind}-{child}")
    for variant, parents in HIDE_TRACKS.items():
        before = [] if variant == "hide-grid" else [("size", 1, 12, 13)]
        sequence = [*before, ("visible", 2, 0, 0), ("remove", 1, 0, 0), ("minimum", 1, 18, 16),
                    ("size", 1, 1, 1), ("add", 1, 0, 0), wait, ("minimum", 1, 0, 0), wait]
        for kind in parents:
            camera(f"panel {kind} {variant}", 128, sequence, f"panel-{kind}-{variant}")


def hide_bounds(kind, variant, step):
    # Hiding the grid shrinks its parent unless the size setter has
    # already stored the full height. A grid parent rereads its own
    # minimum after sorting. Other parents keep the invalidation.
    panel = kind == "PanelContainer"
    if variant == "hide-grid":
        sizes = [(19, 15), (19, 15), (19, 14), (19, 14)]
        stored = (19, 14)
        coverage = [283, 262] if panel else [77]
    elif variant == "hide-flow":
        sizes = [(19, 14), (12, 13), (12, 15), (12, 13), (12, 13)]
        stored = (12, 13) if step else (19, 14)
        coverage = [263, 178, 152] if panel else [72, 65]
    else:
        sizes = [(19, 15)] + [(12, 15)] * 4
        stored = (12, 15) if step else (19, 14)
        coverage = [283, 178, 176]
    if step < len(sizes):
        return sizes[step], stored, coverage[step] if step < len(coverage) else 0
    cached = kind == "GridContainer" or variant == "hide-sized"
    stored = (3, 3) if cached else (18, 16)
    phase = step - len(sizes)
    size = (18, 16) if 1 <= phase <= 3 else stored
    covered = 0 if not panel or phase == 0 else 9 if cached and phase >= 3 else 284
    return size, stored, covered


def track_bounds(name, rows, kind, variant, step):
    if variant in ("single", "wrap"):
        # A second line requests 4 + 4 + 4 pixels after reentry.
        # The child stays capped at 4x4 while its offsets grow.
        wrap = variant == "wrap"
        size = (18, 17) if step < 3 else (4, 12) if wrap and step == 6 else (9, 5)
        offsets = (0, 0) if step == 0 else (18, 17) if step < 6 else size
        if (rows[2][13], rows[2][15]) != offsets or (step == 6 and rows[2][4:6] != (4, 4)):
            raise AssertionError(f"wrong wrapped child in {name}")
        if kind == "PanelContainer":
            initial, final = 303, 48 if wrap else 45
        else:
            initial, final = (60, 28) if wrap else (45, 16)
        return size, size, initial if step == 0 else final if step >= 5 else 0
    if variant in ("asleep", "turn", "leaf"):
        # A hidden grid or flow sorts after the parent's read. When
        # a direction edit also invalidates its leaf, propagation
        # stops at the already invalid container.
        covered = 338 if step == 0 else 68 if variant == "asleep" and step >= 4 else 0
        if kind == "CenterContainer":
            covered = 0
        if step < (3 if variant == "asleep" else 4):
            return (18, 19), (18, 19), covered
        size = (3, 4) if variant == "leaf" and step in (4, 7) else (9, 8)
        stored = size if variant == "asleep" else (18, 4 if variant == "leaf" else 8)
        return size, stored, covered
    if variant in HIDE_TRACKS:
        return hide_bounds(kind, variant, step)
    if variant in ("bound", "resize"):
        # A maximum reaches the parent after its children. The grid
        # also receives a maximum signal from its leaf. The empty
        # flow sorts when its parent fits it to the smaller rectangle.
        size = (18, 14) if step < 3 else (14, 11)
        stored = (18, 14) if step < 5 else size
        covered = 249 if step < 2 else 0 if 3 <= step < 6 else 151
        if variant == "resize" and covered:
            covered -= 1
    elif variant in TRACK_EDITS:
        # A masked minimum still schedules a read. On show, a populated
        # grid signals the parent after sorting, but a plain Control
        # does not listen. Reentry follows a different order from show.
        read = 6 if variant != "masked" else 5
        cached = variant in ("masked", "populated")
        stored = (18, 14) if step < read else (8, 7) if cached else (15, 12)
        size = (15, 12) if read < step < read + 4 else stored
        hidden = step == 2 and read == 6
        covered = 0 if variant == "shown" or hidden or read - 2 <= step <= read else 20
    elif variant == "rtl-grid":
        # The direction notification reads the parent minimum before
        # its child sorts, leaving the cache invalid for the setter.
        size = (18, 14) if step < 5 else (15, 12)
        stored = (18, size[1])
        covered = 20 if step < 2 else 0
    else:
        # Only the populated container receives another child size
        # signal. Its parent must reread the minimum while detached.
        empty = variant not in TRACKS
        stored = (18, 14) if step < 4 else (8, 7) if empty else (15, 12)
        size = (15, 12) if 5 <= step < 8 else stored
        if kind == "CenterContainer":
            covered = 0 if empty or 2 <= step < 5 else 20
            if step == 8 and rows[2][2:4] != ((0, 0) if empty else (3, 2)):
                raise AssertionError(f"wrong reentered center in {name}")
        elif empty:
            covered = [248, 248, 0, 0, 0, 176, 176, 52, 52][step]
        else:
            covered = 249 if step < 2 else 0 if step < 5 else 177
    return size, stored, covered
