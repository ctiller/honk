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

    edits = [
        ("wait", 4, 0, 0), ("position", 1, 23, 12), ("size", 3, 11, 17),
        ("direction", 3, 3, 0), ("anchor-edge", 4, 2, 6), ("scroll", 2, -3, 2),
        ("direction", 6, 3, 0), ("auto", 7, 0, 0), ("position", 1, 12, 21),
        ("repeat-times", 2, 2, 0), ("reparent", 4, 6, 1), ("position", 4, 5, 3),
        ("reparent", 4, 3, 0), ("auto", 7, -4, 0), ("wait", 8, 0, 0),
    ]
    for mode in (0, 16):
        for flags in (0, 1, 2, 3, 256, 259):
            camera(f"scrolling {mode} {flags}", flags | mode | 32 | 128, edits, "control/scroll")

    tracking = [
        ("wait", 2, 0, 0), ("position", 1, 2, 3), ("wait", 2, 0, 0),
        ("size", 1, 20, 18), ("wait", 3, 0, 0), ("size", 1, 20, 18),
        ("position", 1, 6, 4), ("edge", 1, 0, 25), ("pivot-ratio", 1, 4, 4),
        ("rotation", 1, 2, 0), ("rotation", 1, 2, 0), ("scale", 1, 1, 1),
        ("pivot", 1, 2, 3), ("pivot", 1, 2, 3), ("wait", 2, 0, 0),
        ("ignore-camera", 0, 0, 0), ("position", 1, 4, 6), ("wait", 3, 0, 0),
    ]
    for flags in (0, 1, 2, 3, 256, 259):
        camera(f"tracking {flags}", flags | 32 | 128, tracking, "control/tracking")

    # A small change to Mount is large relative to Pod's width. Pod
    # keeps its cached rectangle until a local edit or parent notification.
    wait = ("wait", 2, 0, 0)
    threshold = [wait, ("size", 1, 100, 20), wait, wait, wait, wait,
                 ("pivot", 2, 1, 2), ("edge", 2, 0, 0)]
    for flags, change in [(0, ("edge", 2, 0, 1)), (1, ("anchor-edge", 2, 2, 8)),
                          (2, ("position", 1, 3, 4)), (3, ("direction", 1, 2, 0)),
                          (256, ("grow", 2, 0, 1)), (259, ("size", 1, 101, 20))]:
        camera(f"threshold {flags}", flags | 32 | 128, threshold + [
            change, wait, ("size", 1, 120, 20), wait], "control/threshold")
    for target in (0, 1, 2):
        camera(f"restore {target}", 32 | 128, [
            ("size", 1, 100, 20), ("visible", target, 0, 0),
            ("visible", target, 1, 0), wait], "control/threshold")
    camera("show stripe", 128, [
        ("visible", 0, 0, 0), ("size", 0, 10000, 20),
        ("visible", 0, 1, 0), ("wait", 1, 0, 0)], "control/show")
    for target in (0, 1, 2):
        camera(f"precision {target}", 128, [
            ("wait", target, 0, 0), ("position", 1, 2, 3), wait,
            ("move", 1, 1, 0), ("wait", 1, 0, 0), ("position", 0, 0, 0),
            ("wait", 1, 0, 0), ("reparent", 1, 3, 0), wait], "control/precision")
    panel = ("wait", 4, 0, 0)
    before = [panel, ("direction", 0, 3, 0), panel]
    for target in (2, 3):  # The enclosing branch, then the layer itself.
        for flags in (0, 1, 2, 3, 256, 259):
            camera(f"reentry move {target} {flags}", 128 | flags, before + [
                ("reparent", target, 5, 0), panel], "control/reentry")
            camera(f"reentry detach {target} {flags}", 128 | flags, before + [
                ("remove", target, 0, 0), panel, ("add", target, 5, 0), panel], "control/reentry")
    for action in ("remove", "visible"):
        restore = ("add", 1, 0, 0) if action == "remove" else ("visible", 1, 1, 0)
        for target in (1, 2):
            for change in [("position", 1, 2, 3), ("edge", 1, 0, 8), ("edge", 2, 0, 8),
                           ("grow", 2, 2, 0), ("scale", 1, 2, 1), ("size", 2, 13, 14)]:
                label = f"presence {action} {target} {change[0]} {change[1]}"
                camera(label, 128, [(action, 1, 0, 0), ("wait", target, 0, 0), change,
                                    ("wait", target, 0, 0), restore, wait], "control/precision")
        camera(f"presence {action} 2 direction 2", 128, [(action, 1, 0, 0), wait,
               ("direction", 2, 3, 0), ("size", 2, 12, 7), restore, wait], "control/precision")


def check_controls(corpus, views, ref, stride):
    counts = {"nested": 4, "pivot": 2, "rtl": 6, "limits": 4, "layers": 3, "presets": 17, "cached": 4}
    initial = {}
    for i, frame in enumerate(corpus):
        if frame.startswith(("camera scrolling ", "camera tracking ", "camera threshold ", "camera restore ")):
            check_scrolling(frame, views[frame], ref[i * stride + 32:(i + 1) * stride])
        if frame.startswith(("camera show ", "camera precision ", "camera reentry ")):
            check_refresh(frame, views[frame], ref[i * stride:(i + 1) * stride])
        if frame.startswith("camera presence "):
            check_presence(frame, views[frame], ref[i * stride:(i + 1) * stride])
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


def check_presence(frame, trace, record):
    words = frame.split()
    step = int(words[6]) if len(words) > 6 else 0
    if struct.unpack_from("<I", trace, 68) != (2,) or len(trace) != 200:
        raise AssertionError(f"missing hidden or detached controls in {frame}")
    if any(record[35::4]) != (step == 0 or step >= 5):
        raise AssertionError(f"unexpected visibility in {frame}")
    if words[4] == "direction":
        rtl, = struct.unpack_from("<I", trace, 140)
        if rtl != (step >= (5 if words[2] == "remove" else 3)):
            raise AssertionError(f"wrong direction after an off-screen edit in {frame}")
    if words[4] == "position" and step == 3:
        x, = struct.unpack_from("<f", record)
        if (x == 2) != (words[2] == "remove"):
            raise AssertionError(f"wrong transform after a small position change in {frame}")


def check_refresh(frame, trace, record):
    words = frame.split()
    fields = 5 if words[1] == "reentry" else 3
    step = int(words[fields]) if len(words) > fields else 0
    if len(trace) != 200 or struct.unpack_from("<I", trace, 68) != (2,):
        raise AssertionError(f"missing controls in {frame}")
    if words[1] == "reentry":
        _, rtl, local = struct.unpack_from("<IIf", trace, 136)
        detached = words[2] == "detach" and step in (4, 5)
        if rtl != (step >= 2 and not detached):
            raise AssertionError(f"wrong inherited direction in {frame}")
        if step in (3, 5, 7):
            world, = struct.unpack_from("<f", record)
            if local <= 2 or world != (2 if step == 3 else local):
                raise AssertionError(f"wrong layer cache in {frame}")
    elif words[1] == "show":
        # The child crosses a pixel boundary only when shown again.
        width = 11 if not step else 0 if step < 3 else 10
        if sum(bool(a) for a in record[35::4]) != width * 16:
            raise AssertionError(f"wrong stripe width in {frame}")
    elif step in (2, 5, 7):
        x, = struct.unpack_from("<f", record)
        local, = struct.unpack_from("<f", trace, 80)
        cached = words[2] != "0" and step < 7
        if local != 2 or (x > 2) != cached:
            raise AssertionError(f"wrong global cache in {frame}")


def check_scrolling(frame, trace, pixels):
    # Check the reference independently of the stream parser. The two
    # lists keep initial scene IDs even as the window changes parents.
    words = frame.split()
    scrolling = words[1] == "scrolling"
    fields = 4 if scrolling else 3
    step = int(words[fields]) if len(words) > fields else 0
    start = 80 if scrolling and words[2] == "16" else 68
    gui, scroll = {
        "scrolling": ([3, 4, 6, 8], [2, 7]),
        "tracking": ([1, 3, 4], [0]),
        "threshold": ([1, 2, 4, 5], [0]),
        "restore": ([1, 2, 4, 5], [0]),
    }[words[1]]
    second = start + 4 + len(gui) * 64
    if struct.unpack_from("<I", trace, start) != (len(gui),) or struct.unpack_from("<I", trace, second) != (len(scroll),):
        raise AssertionError(f"missing mixed node lists in {frame}")
    controls = list(struct.iter_unpack("<II14f", trace[start + 4:second]))
    layers = list(struct.iter_unpack("<IIi10f", trace[second + 4:]))
    if [c[0] for c in controls] != gui or [p[0] for p in layers] != scroll:
        raise AssertionError(f"wrong node order in {frame}")
    if words[1] == "restore":
        if (controls[1][4] == 10) != (step >= 3):
            raise AssertionError(f"wrong layout after visibility change in {frame}")
        return
    if words[1] == "threshold":
        mount, pod = controls[:2]
        if 2 <= step <= 8 and (mount[4] != 100 or pod[4] <= 10):
            raise AssertionError(f"lost the cached child width in {frame}")
        if step >= 9 and pod[4] != mount[4] - 90.0 - pod[2]:
            raise AssertionError(f"stale child width after a layout edit in {frame}")
    elif words[1] == "tracking":
        if struct.unpack_from("<i", trace)[0] != 2 or any(layers[0][3:5]) != (step >= 16):
            raise AssertionError(f"missing camera feedback in {frame}")
    elif controls[3][1] != int(step >= 7) or layers[1][1] != int(not 8 <= step < 14):
        raise AssertionError(f"missing direction or autoscroll change in {frame}")
    if not any(pixels[3::4]):
        raise AssertionError(f"empty scrolling scene in {frame}")
