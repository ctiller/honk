"""Retained Control layout and ColorRect rendering."""
import struct


def add_control_cases(camera):
    cases = {
        "nested": [("size", 0, 23, 19), ("size", 1, 18, 22), ("position", 1, 6, 4),
                   ("anchor-edge", 2, 0, 6), ("anchor-edge", 2, 3, 2), ("edge", 1, 1, 21)],
        "pivot": [("rotation", 0, 2, 0), ("pivot", 0, -2, 3), ("pivot-ratio", 1, 4, 3),
                  ("scale", 1, 1, -1), ("size", 0, 20, 18), ("rotation", 0, 0, 0)],
        "limits": [("grow", 1, 1, 0), ("grow", 2, 0, 1), ("size", 2, 25, 22),
                   ("size", 1, 4, 6), ("size", 0, 26, 22), ("edge", 1, 2, 35)],
        "rtl": [("direction", 0, 2, 0), ("direction", 1, 3, 0), ("position", 2, 2, 5),
                ("size", 1, 15, 19), ("direction", 1, 0, 0), ("direction", 0, 3, 0),
                ("reparent", 5, 6, 1), ("reparent", 5, 4, 1)],
        "layers": [("reparent", 4, 1, 0), ("reparent", 4, 3, 1), ("layer-offset", 2, 2, 3),
                   ("size", 3, 17, 14), ("reparent", 4, 1, 1), ("reparent", 4, 3, 0)],
        "presets": [("size", 0, 21, 23), ("size", 0, 26, 28), ("direction", 0, 3, 0),
                    ("visible", 16, 0, 0), ("edge", 9, 0, 6), ("size", 0, 32, 32)],
        "cached": [("grow", 1, 0, 0), ("size", 1, 2, 4), ("position", 1, 7, 5),
                   ("size", 3, 19, 8), ("direction", 0, 3, 0), ("position", 3, 8, 14)],
    }
    for shape, edits in cases.items():
        for flags in (0, 1, 2, 3, 256, 259):
            camera(f"control {shape} {flags}", flags | 128, edits, f"control/{shape}")


def check_controls(corpus, views, ref, stride):
    counts = {"nested": 4, "pivot": 2, "rtl": 6, "limits": 4, "layers": 3, "presets": 17, "cached": 4}
    initial = {}
    for i, frame in enumerate(corpus):
        if frame.startswith("camera control "):
            trace = views[frame]
            shape, flags = frame.split()[2:4]
            count, = struct.unpack_from("<I", trace, 68)
            if count != counts[shape] or len(trace) != 72 + 64 * count:
                raise AssertionError(f"missing control values in {frame}")
            if len(frame.split()) != 4:
                continue
            pixels = ref[i * stride + 32:(i + 1) * stride]
            if not any(pixels[3::4]):
                raise AssertionError(f"empty UI scene {frame}")
            initial[shape, flags] = pixels
            controls = list(struct.iter_unpack("<II14f", trace[72:]))
            if shape == "presets" and len({c[2:6] for c in controls[1:]}) != 16:
                raise AssertionError("anchor presets collapsed")
            if shape == "rtl" and [c[1] for c in controls] != [1, 1, 1, 0, 1, 1]:
                raise AssertionError("missing inherited direction or explicit override")
            if shape == "cached" and [c[2] for c in controls[1:]] != [0.5, 4.0, 22.0]:
                raise AssertionError("missing off-tree size cache effects")
    for shape in ("pivot", "nested"):
        if initial[shape, "0"] == initial[shape, "256"]:
            raise AssertionError(f"missing Control pixel snap in {shape}")
