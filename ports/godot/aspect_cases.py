"""AspectRatioContainer probes for alignment, limits and scaling."""
import struct

VIEWS = {
    "fit": ("", [("aspect-ratio", 0, 12, 0), ("aspect-align", 0, 2, 0),
                 ("aspect-mode", 0, 3, 0), ("aspect-align", 0, 0, 2),
                 ("direction", 0, 3, 0), ("aspect-align", 0, 1, 1)]),
    "cover": ("ratio=0.75\nstretch_mode=3\nalignment_vertical=2\nclip_contents=true",
              [("aspect-mode", 0, 2, 0), ("aspect-align", 0, 0, 0), ("size", 0, 16, 25),
               ("aspect-ratio", 0, 11, 0), ("clip-contents", 0, 0, 0), ("aspect-mode", 0, 1, 0)]),
    "width": ("ratio=1.3333334\nstretch_mode=0\nlayout_direction=3\nalignment_horizontal=0",
              [("size", 0, 11, 23), ("aspect-mode", 0, 1, 0), ("aspect-align", 0, 2, 2),
               ("maximum", 0, 16, 14), ("propagate", 0, 0, 0), ("minimum", 2, 12, 8)]),
    "height": ("ratio=1.75\nstretch_mode=1\nalignment_horizontal=2",
               [("aspect-ratio", 0, 7, 0), ("size-flags", 1, 4, 8), ("visible", 2, 0, 0),
                ("aspect-align", 0, 0, 2), ("visible", 2, 1, 0), ("aspect-mode", 0, 0, 0)]),
}


def write_aspects(work):
    for name, (settings, _) in VIEWS.items():
        scene = f"""[gd_scene format=3]

[node name="Ratio" type="AspectRatioContainer"]
offset_left=3
offset_top=4
offset_right=29
offset_bottom=23
{settings}

[node name="Background" type="ColorRect" parent="."]
layout_mode=2
custom_minimum_size=Vector2(7,8)
color=Color(0,1,0,1)

[node name="Edge" type="ColorRect" parent="."]
layout_mode=2
size_flags_horizontal=8
size_flags_vertical=4
custom_minimum_size=Vector2(5,13)
color=Color(1,0,0,1)
"""
        (work / f"aspect-{name}.tscn").write_text(scene, encoding="utf-8")


def add_aspects(camera):
    wait = ("wait", 0, 0, 0)
    for name, (_, edits) in VIEWS.items():
        sequence = [wait]
        for edit in edits:
            sequence.extend((edit, wait))
        for flags in (0, 259):
            camera(f"aspect {name} {flags}", flags | 128, sequence, f"aspect-{name}")


def check_aspects(frames, views, ref, stride):
    expected = {
        ("fit", 1, 1): (3.5, 0, 19, 19),
        ("fit", 2, 1): (3.5, 0, 19, 19),
        ("fit", 7, 1): (-2.5, 0, 28.5, 19),
        ("fit", 11, 2): (-2.5, 3, 5, 13),
        ("fit", 13, 1): (-1.25, 0, 28.5, 19),
        ("cover", 3, 1): (5.875, 0, 14.25, 19),
        ("cover", 5, 2): (9.25, 3, 5, 13),
        ("cover", 9, 2): (11, 0, 5, 13),
        ("width", 1, 1): (0, -0.25, 26, 19.5),
        ("width", 3, 1): (0, 7.375, 11, 8.25),
        ("width", 13, 2): (0, 3, 12, 8),
        ("height", 1, 1): (-7.25, 0, 33.25, 19),
        ("height", 5, 1): (13.375, 11, 7, 8),
        ("height", 11, 2): (11.625, 3, 5, 13),
    }
    images = {}
    for i, frame in enumerate(frames):
        if not frame.startswith("camera aspect "):
            continue
        _, _, name, flags, *action = frame.split()
        step = int(action[0]) if action else 0
        data = views[frame]
        if len(data) != 264 or struct.unpack_from("<I", data, 68) != (3,):
            raise AssertionError(f"missing aspect children in {frame}")
        for node, row in enumerate(struct.iter_unpack("<II14f", data[72:])):
            rect = expected.get((name, step, node))
            if row[0] != node or (rect and row[2:6] != rect):
                raise AssertionError(f"unexpected control {node} in {frame}: {row}")
        images[name, flags, step] = ref[i * stride + 32:(i + 1) * stride]
    for flags in ("0", "259"):
        for name, (_, edits) in VIEWS.items():
            samples = {images[name, flags, step] for step in range(2 + 2 * len(edits))}
            if len(samples) < 4 or any(not any(image) for image in samples):
                raise AssertionError(f"missing aspect edits in {name} {flags}")
