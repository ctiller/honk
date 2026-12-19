"""ReferenceRect draws a centered border only when enabled at runtime."""
import struct


BORDERS = {
    "default": "",
    "shown": "editor_only=false",
    "subpixel": "editor_only=false\nborder_width=0.75",
    "clamped": "editor_only=false\nborder_width=-1",
    "filled": "editor_only=false\nborder_width=12",
    "clipped": "editor_only=false\nclip_contents=true\nborder_width=4",
    "alpha": "editor_only=false\nborder_color=Color(0,1,0,0.5)\nborder_width=3",
    "rotated": "editor_only=false\nrotation=0.23\nscale=Vector2(0.75,1.25)",
    "flipped": "editor_only=false\nscale=Vector2(-0.9,0.65)\npivot_offset=Vector2(7,5)",
}


def write_borders(work):
    for name, props in BORDERS.items():
        scene = f"""[gd_scene format=3]
[node name="Frame" type="ReferenceRect"]
offset_left=7
offset_top=6
offset_right=23
offset_bottom=18
{props}
"""
        (work / f"border-{name}.tscn").write_text(scene, encoding="utf-8")


def add_borders(camera):
    edits = [("editor-only", 0, 0, 0), ("border-width", 0, 8, 0), ("border-color", 0, 1, 2),
             ("clip-contents", 0, 1, 0), ("clip-contents", 0, 0, 0), ("border-width", 0, -1, 0),
             ("border-width", 0, 1, 0), ("border-width", 0, 9, 0), ("size", 0, 19, 2),
             ("size", 0, 0, 0), ("size", 0, 10, 10), ("border-width", 0, 40, 0),
             ("editor-only", 0, 1, 0), ("border-color", 0, 3, 3), ("editor-only", 0, 0, 0)]
    for name in BORDERS:
        camera(f"reference {name}", 128, edits, f"border-{name}")


def check_borders(frames, views, ref, stride):
    for i, name in enumerate(frames):
        if not name.startswith("camera reference "):
            continue
        _, _, variant, *action = name.split()
        step = int(action[0]) if action else 0
        data = views[name]
        if len(data) != 136 or struct.unpack_from("<II", data, 68) != (1, 0):
            raise AssertionError(f"missing frame control in {name}")
        size = (16, 12) if step < 9 else (19, 2) if step == 9 else (0, 0) if step == 10 else (10, 10)
        if struct.unpack_from("<4f", data, 80) != (7, 6, *size):
            raise AssertionError(f"border changed layout in {name}")
        # A 2px border covers an 18x14 rectangle minus its 14x10 interior.
        # Clipping removes its outer half. A width reaching either side
        # fills the grown rectangle, even on a zero-sized control.
        counts = [56, 56, 112, 112, 52, 112, 0, 0, 112, 84, 4, 80, 400, 0, 0, 400]
        if variant == "rotated":
            counts = [53, 53, 107, 107, 91, 107, 0, 12, 117, 85, 6, 84, 373, 0, 0, 373]
        elif variant == "flipped":
            counts = [22, 22, 66, 66, 34, 66, 0, 8, 88, 57, 4, 53, 234, 0, 0, 234]
        elif variant == "clipped":
            counts[:4] = [96, 96, 52, 52]
        elif variant == "default":
            counts[0] = 0
        else:
            initial = {"filled": 672, "alpha": 168, "clamped": 0, "subpixel": 0}.get(variant, 56)
            counts[:2] = [initial, initial]
        rgba = ref[i * stride + 32:(i + 1) * stride]
        pixels = [p for p in struct.iter_unpack("4B", rgba) if p[3]]
        if len(pixels) != counts[step]:
            raise AssertionError(f"wrong border coverage in {name}")
        # Half intensity rounds in opposite directions on the two GPUs.
        if step == 15:
            colors = {(143, 95, 191, 191), (143, 96, 191, 191)}
        elif step >= 3:
            colors = {(32, 63, 127, 127), (32, 64, 128, 128)}
        elif variant == "alpha":
            colors = {(0, 127, 0, 127), (0, 128, 0, 128)}
        else:
            colors = {(255, 0, 0, 255)}
        if pixels and (len(set(pixels)) != 1 or pixels[0] not in colors):
            raise AssertionError(f"wrong border color or overlapping corners in {name}")
