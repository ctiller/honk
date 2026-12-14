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

    for mode in (0, 16):
        for flags in (0, 1, 2, 3, 256, 259):
            camera(f"view {mode} {flags}", flags | mode | 128, [
                ("position", 1, 2, 3), ("wait", 2, 0, 0), ("wait", 3, 0, 0),
                ("position", 0, 0, 0), ("wait", 1, 0, 0), ("wait", 2, 0, 0),
                ("position", 1, 7, 6), ("wait", 3, 0, 0)], "control/view")
    for swap in (0, 1):
        first = ("current", 5, 0, 0) if swap else ("wait", 0, 0, 0)
        camera(f"switch {swap}", 128, [first, ("position", 4, 8, 4),
               ("current", 5, 0, 0), ("wait", 4, 0, 0), ("current", 2, 0, 0),
               ("position", 1, 2, 3), ("wait", 3, 0, 0)], "control/view")
    for target in (1, 2, 3):
        for mode in ("remove", "move", "keep"):
            take = [("remove", 2, 0, 0), ("wait", 2, 0, 0), ("wait", 3, 0, 0),
                    ("add", 2, 4, 0)] if mode == "remove" else [("reparent", 2, 4, int(mode == "keep"))]
            camera(f"offtree {mode} {target}", 128, [
                ("remove", 1, 0, 0), ("remove", 4, 0, 0), ("wait", target, 0, 0),
                *take, ("wait", 3, 0, 0), ("position", 4, 9, 4), ("wait", 2, 0, 0),
                ("wait", 3, 0, 0), ("position", 3, 1, 2), ("add", 4, 0, 0),
                ("wait", 3, 0, 0), ("add", 1, 0, 0)], "control/offtree")

    for source, destination in ((2, 3), (3, 2)):
        for mode in ("direct", "read", "local"):
            for override in (0, 1):
                edits = [("direction", 1, source, 0), ("direction", 4, destination, 0),
                         ("direction", 3, 2 if override else 0, 0), ("remove", 4, 0, 0)]
                if mode == "read":
                    edits.append(("remove", 2, 0, 0))
                    edits.append(("add", 2, 4, 0))
                else:
                    edits.append(("reparent", 2, 4, int(mode == "direct")))
                edits.extend([("wait", 3, 0, 0), ("position", 2, 7, 8),
                              ("add", 4, 0, 0), ("wait", 3, 0, 0)])
                camera(f"transfer {source} {mode} {override}", 128, edits, "control/transfer")

    clips = {
        "scissor": [("clip-contents", 2, 0, 0), ("clip-contents", 1, 0, 0),
                    ("clip-contents", 2, 1, 0), ("clip-contents", 1, 1, 0),
                    ("rotation", 1, 3, 0), ("scale", 2, -1, 2), ("position", 8, 21, 12),
                    ("position", 1, -8, 8), ("size", 1, 0, 0), ("clip-contents", 1, 0, 0)],
        "subpixel": [("edge", 0, 2, 23), ("edge", 0, 2, 24), ("edge", 0, 2, 32),
                     ("position", 0, -2, 0), ("size", 0, 4, 8), ("position", 0, 31, 29),
                     ("position", 0, 32, 32), ("clip-contents", 0, 0, 0)],
        "sorted": [("edge", 0, 0, 30), ("y-sort", 0, 0, 0), ("y-sort", 0, 1, 0),
                   ("size", 1, 0, 0), ("position", 1, 24, 21), ("clip-contents", 0, 0, 0),
                   ("size", 1, 8, 8), ("clip-contents", 0, 1, 0), ("size", 0, 0, 0)],
        "repeated": [("repeat-times", 0, 3, 0), ("rotation", 0, 2, 0), ("repeat-size", 0, 0, 7),
                     ("scroll", 0, 3, 2), ("rotation", 1, 2, 0), ("repeat-size", 0, 0, 0)],
    }
    for shape, edits in clips.items():
        for flags in (0, 1, 2, 3, 256, 259):
            options = flags | 128 | (32 if shape == "repeated" else 0)
            camera(f"clipping {shape} {flags}", options, edits, f"control/{shape}")
    camera("clipping boundary 256", 128 | 256, [
        ("reparent", 4, 0, 0), ("visible", 2, 0, 0), ("visible", 2, 1, 0),
        ("position", 2, 32, 6), ("position", 2, 33, 6), ("reparent", 4, 3, 0),
        ("visible", 2, 0, 0), ("reparent", 4, 0, 0)], "control/boundary")
    camera("clipping early 256", 32 | 128 | 256, [
        wait, ("scale", 2, 1, 1), wait, ("scale", 2, 2, 1), wait,
        ("position", 3, -3, 1), ("scale", 2, 1, 1), wait,
        ("y-sort", 2, 0, 0), ("scale", 2, 2, 1), wait], "control/early")
    add_texture_rect_cases(camera)


def add_texture_rect_cases(camera):
    for flags in (0, 259):
        camera(f"picture overlay {flags}", flags | 128, [
            ("expand", 1, 2, 0), ("wait", 1, 0, 0)], "control/fit_layer")
        camera(f"picture parent {flags}", flags | 128, [
            ("position", 1, 2, 2), ("visible", 1, 1, 0), ("wait", 0, 0, 0)], "control/fit_parent")
        camera(f"picture lens {flags}", flags | 160, [
            ("expand", 1, 2, 0), ("wait", 0, 0, 0)], "control/fit_camera")
        for keep, shape in enumerate(("slot", "restore")):
            camera(f"picture {shape} {flags}", flags | 128, [
                ("reparent", 1, 3, keep), ("wait", 0, 0, 0), ("position", 2, 1, 1),
                ("visible", 1, 1, 0), ("wait", 0, 0, 0)], "control/fit_slot")
        camera(f"picture growth {flags}", flags | 128, [
            ("grow", 1, 0, 0), ("wait", 0, 0, 0)], "control/hidden_chain")
        limits = [("wait", 0, 0, 0), ("visible", 4, 1, 0), ("wait", 0, 0, 0)]
        for node in (1, 5):
            limits += [("remove", node, 0, 0), ("expand", node, 1, 0),
                       ("size", node, 1, 1), ("add", node, 0, 0)]
        camera(f"picture limits {flags}", flags | 128, limits, "control/fit_limits")
    for shape in ("picture", "chip", "ramp", "padded"):
        modes = []
        for mode in range(7):
            modes += [("stretch", 0, mode, 0), ("flip", 0, 1, 0),
                      ("flip", 0, 1, 1), ("flip", 0, 0, 1), ("flip", 0, 0, 0)]
        for flags in (0, 1, 2, 3, 256, 259):
            camera(f"picture {shape} {flags}", flags | 128, modes, f"control/{shape}")
    fits = []
    for mode in range(6):
        fits += [("expand", 0, mode, 0), ("edge", 0, 2, 52), ("edge", 0, 3, 76),
                 ("size", 0, 14, 4), ("edge", 0, 0, 36), ("size", 0, 3, 12)]
    edits = [("size", 0, 13, 10), ("clip-contents", 1, 1, 0), ("stretch", 1, 3, 0),
             ("size", 0, 27, 24), ("expand", 1, 3, 0), ("direction", 0, 3, 0),
             ("expand", 1, 5, 0), ("clip-contents", 1, 0, 0), ("stretch", 1, 6, 0),
             ("rotation", 1, 2, 0), ("size", 0, 19, 17), ("reparent", 1, 4, 0)]
    for flags in (0, 1, 2, 3, 256, 259):
        camera(f"picture fit {flags}", flags | 128, fits, "control/fit")
        camera(f"picture contact {flags}", flags | 128, edits, "control/contact")
        anchor = []
        for change in [("size", 0, 22, 18), ("size", 0, 19, 7), ("expand", 1, 5, 0),
                       ("anchor-edge", 1, 2, 7), ("size", 0, 10, 4), ("visible", 1, 0, 0),
                       ("expand", 1, 2, 0), ("size", 0, 25, 13), ("visible", 1, 1, 0),
                       ("direction", 0, 3, 0), ("expand", 1, 0, 0), ("size", 0, 8, 5)]:
            anchor += [change, ("wait", 1, 0, 0)]
        camera(f"picture anchored {flags}", flags | 128, anchor, "control/anchor_image")
        camera(f"picture hidden {flags}", flags | 128, [
            ("visible", 0, 0, 0), ("expand", 0, 1, 0), ("size", 0, 2, 4),
            ("visible", 0, 1, 0), ("wait", 0, 0, 0)], "control/fit")
        camera(f"picture detached {flags}", flags | 128, [
            ("remove", 1, 0, 0), ("expand", 1, 1, 0), ("size", 1, 2, 4),
            ("add", 1, 0, 0), ("wait", 1, 0, 0)], "control/contact")
        camera(f"picture resize {flags}", flags | 128, [
            ("visible", 1, 0, 0), ("size", 0, 12, 14), ("size", 0, 19, 7),
            ("expand", 1, 5, 0), ("size", 0, 24, 12), ("size", 1, 2, 4),
            ("visible", 1, 1, 0), ("wait", 1, 0, 0)], "control/anchor_image")
        camera(f"picture nested {flags}", flags | 128, [
            ("visible", 1, 0, 0), ("size", 0, 24, 6),
            ("visible", 1, 1, 0), ("wait", 0, 0, 0)], "control/nested_image")
        camera(f"picture invalidate {flags}", flags | 128, [
            ("visible", 1, 0, 0), ("expand", 1, 2, 0), ("remove", 1, 0, 0),
            ("expand", 1, 1, 0), ("size", 1, 2, 4), ("add", 1, 0, 0),
            ("visible", 1, 1, 0), ("wait", 0, 0, 0)], "control/contact")
        camera(f"picture preserve {flags}", flags | 128, [
            ("expand", 1, 2, 0), ("reparent", 1, 4, 1), ("wait", 0, 0, 0)], "control/contact")
        camera(f"picture settle {flags}", flags | 128, [
            ("edge", 2, 2, 24), ("edge", 1, 2, 2), ("wait", 1, 0, 0),
            ("expand", 2, 5, 0), ("expand", 1, 1, 0), ("size", 2, 14, 1),
            ("wait", 1, 0, 0)], "control/nested_image")
        paired = []
        for mode, width, height in [(1, 2, 3), (2, 1, 9), (3, 4, 2),
                                    (4, 17, 3), (5, 4, 2), (0, 1, 1)]:
            paired += [("expand-size", 0, mode, (width << 8) | height), ("wait", 0, 0, 0)]
        camera(f"picture paired {flags}", flags | 128, paired, "control/fit")
        camera(f"picture short {flags}", flags | 128, [
            ("expand-size", 0, 5, (4 << 8) | 1), ("wait", 0, 0, 0)], "control/short_image")
        camera(f"picture origin {flags}", flags | 128, [
            ("reparent", 1, 2, 1), ("wait", 0, 0, 0)], "control/fit_origin")
        camera(f"picture entry {flags}", flags | 128, [
            ("remove", 1, 0, 0), ("expand", 2, 0, 0), ("size", 2, 2, 1),
            ("add", 1, 0, 0), ("visible", 1, 1, 0), ("wait", 1, 0, 0)], "control/hidden_image")
        camera(f"picture chain {flags}", flags | 128, [
            ("wait", 0, 0, 0), ("position", 2, 3, 4), ("expand", 2, 1, 0),
            ("visible", 0, 1, 0), ("wait", 0, 0, 0)], "control/hidden_chain")
        camera(f"picture cascade {flags}", flags | 128, [
            ("expand", 0, 2, 0), ("wait", 0, 0, 0), ("position", 2, 1, 3),
            ("visible", 2, 1, 0), ("wait", 0, 0, 0)], "control/resize_chain")
        for name, change in [("empty", ("expand", 2, 2, 0)), ("blank", ("size", 2, 12, 15))]:
            camera(f"picture {name} {flags}", flags | 128, [
                change, ("remove", 1, 0, 0), ("expand", 1, 0, 0), ("size", 1, 2, 1),
                ("add", 1, 0, 0), ("wait", 0, 0, 0)], "control/empty_image")
        camera(f"picture deferred {flags}", flags | 128, [
            ("visible", 2, 0, 0), ("size", 0, 24, 5), ("remove", 1, 0, 0),
            ("expand", 1, 1, 0), ("size", 1, 2, 1), ("add", 1, 0, 0),
            ("wait", 0, 0, 0)], "control/nested_image")
        camera(f"picture reveal {flags}", flags | 128, [
            ("visible", 1, 0, 0), ("expand", 2, 2, 0), ("visible", 1, 1, 0),
            ("remove", 1, 0, 0), ("expand", 1, 0, 0), ("size", 1, 1, 1),
            ("add", 1, 0, 0), ("wait", 1, 0, 0)], "control/nested_image")
        camera(f"picture mirror {flags}", flags | 128, [
            ("visible", 0, 0, 0), ("expand", 2, 5, 0), ("direction", 1, 3, 0),
            ("remove", 1, 0, 0), ("expand", 1, 1, 0), ("size", 1, 1, 1),
            ("add", 1, 0, 0), ("visible", 0, 1, 0), ("wait", 1, 0, 0)], "control/nested_image")
        for name, mode in [("inherit", 1), ("proportional", 3)]:
            camera(f"picture {name} {flags}", flags | 128, [
                ("visible", 0, 0, 0), ("expand", 1, mode, 0), ("direction", 1, 2, 0),
                ("remove", 1, 0, 0), ("expand", 2, 1, 0), ("size", 2, 1, 1),
                ("add", 1, 0, 0), ("visible", 0, 1, 0), ("wait", 0, 0, 0)], "control/nested_image")
        for name, start in [("together", [("expand-size", 1, 0, (1 << 8) | 2)]),
                            ("apart", [("expand", 1, 0, 0), ("size", 1, 1, 2)])]:
            camera(f"picture {name} {flags}", flags | 128, start + [
                ("remove", 1, 0, 0), ("expand", 1, 1, 0), ("size", 1, 1, 1),
                ("add", 1, 0, 0), ("wait", 0, 0, 0)], "control/nested_image")
        for name, first in [("cached", ("wait", 2, 0, 0)),
                            ("direction", ("direction", 1, 2, 0)),
                            ("ancestor", ("expand", 2, 2, 0)),
                            ("child", ("size", 2, 12, 15))]:
            camera(f"picture {name} {flags}", flags | 128, [
                first, ("remove", 1, 0, 0), ("expand", 1, 0, 0), ("size", 1, 2, 1),
                ("add", 1, 0, 0), ("wait", 0, 0, 0)], "control/nested_image")
    moves = [("reparent", 1, 3, 1), ("wait", 1, 0, 0),
             ("reparent", 1, 0, 1), ("wait", 1, 0, 0)]
    for flags in (0, 259):
        camera(f"mount scale {flags}", flags | 160, moves, "control/fit_scale")
    camera("mount scroll 0", 160, moves, "control/fit_scroll")
    camera("mount pivot 0", 160, moves, "control/fit_pivot")
    camera("mount lens 0", 160, moves, "control/fit_lens")
    camera("mount solid 0", 160, moves, "control/scale_card")
    camera("mount return 0", 160, [
        ("remove", 1, 0, 0), ("reparent", 2, 4, 1), ("wait", 2, 0, 0),
        ("add", 1, 0, 0)], "control/fit_return")
    for shape in ("branch", "hidden_slot"):
        camera(f"mount {shape} 0", 160, [
            ("reparent", 1, 4, 1), ("wait", 1, 0, 0), ("reparent", 1, 0, 1),
            ("wait", 1, 0, 0)], f"control/fit_{shape}")
    camera("mount drag 0", 160, moves, "control/fit_drag")
    camera("mount eased 0", 160, moves, "control/fit_drag_eased")
    camera("mount deferred 0", 160, [
        ("anchor", 2, 0, 0), ("drag-x", 2, -6, 0), ("drag-y", 2, 4, 0),
        ("reparent", 1, 3, 1), ("anchor", 2, 1, 0), ("wait", 2, 0, 0),
        ("reparent", 1, 0, 1), ("wait", 1, 0, 0)], "control/fit_drag_eased")
    camera("motion drag return", 16, [
        ("drag-x", 1, 4, 0), ("reparent", 1, 2, 1), ("position", 1, 9, 0),
        ("drag-x", 1, -2, 0), ("reparent", 1, 0, 1), ("wait", 1, 0, 0)], "motion_drag")


def check_mount(frame, data, record):
    words = frame.split()
    shape = words[2]
    step = int(words[4]) if len(words) > 4 else 0
    count = 3 if shape in ("return", "branch", "hidden_slot") else 2
    end = 72 + 64 * count
    if (len(data) != end + 56 or struct.unpack_from("<II", data, 68) != (count, 1)
            or struct.unpack_from("<II", data, end) != (1, 0)):
        raise AssertionError(f"missing camera mount in {frame}")
    if shape in ("drag", "eased", "deferred"):
        if struct.unpack_from("<i", data)[0] != 2:
            raise AssertionError(f"lost drag camera in {frame}")
        x, y = struct.unpack_from("<2f", data, 28)
        if shape == "drag" and step and x != -13.200000762939453:
            raise AssertionError(f"reapplied the drag offset in {frame}")
        if shape == "eased" and step == 1 and (x, y) != (-13.13671875, -14.841796875):
            raise AssertionError(f"wrong smoothed drag center in {frame}")
        if shape == "deferred" and step == 5 and (x, y) != (-4.574485778808594, -2.9526844024658203):
            raise AssertionError(f"lost an offset while using a fixed anchor in {frame}")
        return
    if shape == "return":
        if step == 2:
            local, = struct.unpack_from("<f", data, 144)
            center, = struct.unpack_from("<f", data, 28)
            world, = struct.unpack_from("<f", record)
            if (local, center, world) != (15.9921875, 0, 7.9921875):
                raise AssertionError(f"missed the returning camera in {frame}")
        return
    if shape in ("branch", "hidden_slot"):
        if shape == "hidden_slot" and step == 1:
            x, = struct.unpack_from("<f", data, 80)
            if not -9.34 < x < -9.33 or any(record[35::4]):
                raise AssertionError(f"camera missed the hidden entry size in {frame}")
        if step >= 3:
            x, width = struct.unpack_from("<f4xf", data, 144)
            parent_width, = struct.unpack_from("<f", data, 88)
            if x != width or x * 2 != parent_width or not x:
                raise AssertionError(f"child missed the final width in {frame}")
        return
    if shape in ("pivot", "lens"):
        if step:
            shift, offset, origin = ((-(2 ** -14), 0, -8) if shape == "pivot" else (2 ** -8, 0.5, -512))
            local, = struct.unpack_from("<f", data, 80)
            center, = struct.unpack_from("<f", data, 28)
            world, = struct.unpack_from("<f", record)
            if local != (shift if step < 3 else 0) or center != origin + offset or world != origin:
                raise AssertionError(f"missed a move near the pivot in {frame}")
        return
    if shape == "scroll":
        if step >= 3:
            # One binary32 step at the world origin's magnitude changes
            # the local position without invalidating the camera's read.
            local, = struct.unpack_from("<f", data, 80)
            world, = struct.unpack_from("<f", record)
            if local != 0.0234375 - 2 ** -20 or world != -15.953125:
                raise AssertionError(f"wrong world cache after reparent in {frame}")
        return
    scale = 2 if step in (1, 2) else 1
    x, y, right, down = struct.unpack_from("<ffff", record)
    area = 48 if shape == "solid" else 38
    if (right - x, down - y) != (scale, 0) or sum(a > 0 for a in record[35::4]) != area * scale * scale:
        raise AssertionError(f"wrong camera mount scale in {frame}")


def check_pictures(corpus, views, ref, stride):
    images = {}
    for i, frame in enumerate(corpus):
        if not frame.startswith("camera picture "):
            continue
        words = frame.split()
        shape, flags = words[2:4]
        step = int(words[4]) if len(words) > 4 else 0
        data = views[frame]
        count = {"fit": 2, "contact": 4, "anchored": 3, "hidden": 2,
                 "detached": 4, "resize": 3, "nested": 3, "invalidate": 4,
                 "preserve": 4, "settle": 3, "paired": 2, "cached": 3,
                 "ancestor": 3, "child": 3, "direction": 3, "origin": 3,
                 "together": 3, "apart": 3, "deferred": 3, "inherit": 3,
                 "proportional": 3, "reveal": 3, "mirror": 3, "entry": 3,
                 "empty": 3, "blank": 3, "chain": 3, "cascade": 3,
                 "overlay": 3, "growth": 3, "limits": 6, "parent": 2,
                 "slot": 4, "restore": 4}.get(shape, 1)
        if shape == "lens":
            # The trace precedes the deferred resize. The draw already
            # uses the new camera transform on the frame of the edit.
            if (len(data) != 192 or struct.unpack_from("<II", data, 68) != (1, 1)
                    or struct.unpack_from("<II", data, 136) != (1, 0)):
                raise AssertionError(f"missing scrolling ancestor in {frame}")
            pixels = ref[i * stride + 32:(i + 1) * stride]
            columns = {j % 32 for j, alpha in enumerate(pixels[3::4]) if alpha}
            if columns != set(range(6, 14 if step == 0 else 20)):
                raise AssertionError(f"late camera transform after resize in {frame}")
            continue
        if len(data) != 72 + count * 64 or struct.unpack_from("<I", data, 68) != (count,):
            raise AssertionError(f"missing TextureRect layout in {frame}")
        pixels = ref[i * stride + 32:(i + 1) * stride]
        if shape in ("hidden", "detached") and step >= 3:
            # Off-tree size requests retain the old minimum, whereas
            # hidden controls still invalidate the minimum on edits.
            if shape == "detached":
                size = struct.unpack_from("<ff", data, 152)
                expected = (8, 6) if step == 3 else (28.25, 19)
            else:
                size = struct.unpack_from("<ff", data, 88)
                expected = (2, 4)
            if size != expected:
                raise AssertionError(f"wrong minimum after an expand edit in {frame}")
        elif shape == "limits":
            sizes = [struct.unpack_from("<ff", data, 88 + 64 * j) for j in range(1, 6)]
            if step < 2 and sizes != [(10, 6), (6, 6), (6, 10), (23, 12), (6, 6)]:
                raise AssertionError(f"wrong maximum during hidden entry in {frame}")
            if (step == 6 and sizes[0] != (1, 1)) or (step == 10 and sizes[4] != (6, 1)):
                raise AssertionError(f"wrong minimum after hidden exit in {frame}")
        elif shape == "parent":
            expected = 6 if step >= 2 else 0
            if struct.unpack_from("<ff", data, 152) != (1, 6) or sum(a > 0 for a in pixels[3::4]) != expected:
                raise AssertionError(f"parent settled before child entry in {frame}")
        elif shape == "restore" and step:
            if struct.unpack_from("<ff", data, 216) != (20, 9) or (step >= 4 and not any(pixels[3::4])):
                raise AssertionError(f"lost a child resize during reparent in {frame}")
        elif shape == "growth":
            if struct.unpack_from("<ff", data, 216) != ((32, 32) if step else (8, 8)):
                raise AssertionError(f"lost the resize between growth setters in {frame}")
        elif shape == "overlay":
            if struct.unpack_from("<ff", data, 216) != (32, 32) or pixels != bytes((0, 255, 255, 255)) * 1024:
                raise AssertionError(f"ancestor resize crossed a CanvasLayer in {frame}")
        elif shape == "cascade" and step >= 2:
            x, y, width, height = struct.unpack_from("<ffff", data, 208)
            if (width, height) != (10, 10) or (step >= 3 and (x, y) != (1, 3)):
                raise AssertionError(f"lost a deferred resize in {frame}")
        elif shape == "chain":
            if struct.unpack_from("<ff", data, 216) != (8, 8 if step < 4 else 32):
                raise AssertionError(f"lost an intermediate parent size in {frame}")
        elif shape == "entry" and step >= 3:
            if struct.unpack_from("<ff", data, 216) != ((8, 6) if step == 3 else (18, 26)):
                raise AssertionError(f"wrong child size after hidden entry in {frame}")
        elif shape in ("cached", "direction", "ancestor", "child", "empty", "blank") and step >= 4:
            size = struct.unpack_from("<ff", data, 152)
            cached = shape in ("cached", "direction")
            expected = (20, 1) if cached else (8, 6)
            if step > 4:
                expected = (24, 21) if cached else (12, 26)
            if size != expected:
                raise AssertionError(f"wrong ancestor minimum in {frame}")
        elif shape in ("together", "apart"):
            request = 4 if shape == "together" else 5
            if step >= request:
                size = struct.unpack_from("<ff", data, 152)
                expected = (1, 1) if shape == "together" else (8, 6)
                if step > request:
                    expected = (5, 21) if shape == "together" else (12, 26)
                if size != expected:
                    raise AssertionError(f"out-of-order minimum notifications in {frame}")
        elif shape in ("reveal", "mirror") and step >= 6:
            width, height = struct.unpack_from("<ff", data, 152)
            expected = 20 if shape == "reveal" else 1
            if (width, height) != ((expected, 1) if step == 6 else (expected + 4, 21)):
                raise AssertionError(f"wrong parent size after child expand in {frame}")
        elif shape in ("inherit", "proportional") and step >= 6:
            height, = struct.unpack_from("<f", data, 220)
            expected = (2 if shape == "inherit" else 40/3) + (20 if step > 6 else 0)
            if abs(height - expected) > 0.00001:
                raise AssertionError(f"wrong hidden minimum after direction change in {frame}")
        elif shape == "origin" and step:
            y, width, height = struct.unpack_from("<fff", data, 148)
            if y != 1.5 or width <= height:
                raise AssertionError(f"lost the cached fit height at the snap boundary in {frame}")
        elif shape == "short" and step:
            # The proportional minimum returns to 3 after the size
            # setter used 2.25. There is no second resize on the draw.
            if struct.unpack_from("<ff", data, 88) != (4, 2.25):
                raise AssertionError(f"unchanged minimum forced a resize in {frame}")
        elif shape == "paired" and step in (1, 2):
            size = struct.unpack_from("<ff", data, 88)
            right, bottom = struct.unpack_from("<f4xf", data, 124)
            if size != (2, 3) or (right, bottom) != (9, 11):
                raise AssertionError(f"size setter reused the previous minimum in {frame}")
        elif shape == "nested" and step >= 3:
            if struct.unpack_from("<ff", data, 216) != (6, 6):
                raise AssertionError(f"nested TextureRect missed the show notification in {frame}")
        elif shape == "anchored":
            width, height = struct.unpack_from("<ff", data, 152)
            # Width tracks height only after the resize notification,
            # including the 17-pixel limit. Showing refreshes immediately.
            expected = {0: (44/3, 11), 1: (44/3, 17), 2: (68/3, 17),
                        3: (68/3, 7), 4: (28/3, 7), 5: (28/3, 7),
                        6: (4.75, 7), 15: (10, 13), 17: (13, 13), 22: (10, 13), 24: (8, 6)}
            if step in expected and any(abs(a - b) > 0.00001 for a, b in zip((width, height), expected[step])):
                raise AssertionError(f"wrong fit timing in {frame}")
            if any(pixels[3::4]) == (11 <= step < 17):
                raise AssertionError(f"wrong TextureRect visibility in {frame}")
        elif count == 1 and flags == "0":
            if not any(pixels[3::4]):
                raise AssertionError(f"empty TextureRect in {frame}")
            images.setdefault(shape, []).append(pixels)

    for shape in ("picture", "chip", "padded", "ramp"):
        frames = images.get(shape, [])
        if len(frames) != 36 or len(set(frames[1::5])) < 6:
            raise AssertionError(f"missing stretch modes for {shape}")
        for mode in range(7):
            start = 1 + 5 * mode
            group = frames[start:start + 5]
            # Tiling an unpadded AtlasTexture uses a zero-margin
            # nine-patch, where flips do not reverse the sample order.
            distinct = 1 if shape == "chip" and mode == 1 else 4
            if len(set(group[1:])) != distinct:
                raise AssertionError(f"wrong flip coverage for {shape} mode {mode}")


def check_controls(corpus, views, ref, stride):
    check_pictures(corpus, views, ref, stride)
    counts = {"nested": 4, "pivot": 2, "rtl": 6, "limits": 4, "layers": 3, "presets": 17, "cached": 4}
    initial = {}
    for i, frame in enumerate(corpus):
        if frame.startswith("camera mount "):
            check_mount(frame, views[frame], ref[i * stride:(i + 1) * stride])
        if frame.startswith("camera clipping "):
            check_clipping(frame, views[frame], ref[i * stride + 32:(i + 1) * stride])
        if frame.startswith(("camera scrolling ", "camera tracking ", "camera threshold ", "camera restore ")):
            check_scrolling(frame, views[frame], ref[i * stride + 32:(i + 1) * stride])
        if frame.startswith(("camera show ", "camera precision ", "camera reentry ")):
            check_refresh(frame, views[frame], ref[i * stride:(i + 1) * stride])
        if frame.startswith(("camera view ", "camera switch ", "camera offtree ")):
            check_world(frame, views[frame], ref[i * stride:(i + 1) * stride])
        if frame.startswith("camera transfer "):
            check_transfer(frame, views[frame])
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


def check_clipping(frame, trace, pixels):
    words = frame.split()
    shape, flags = words[2:4]
    step = int(words[4]) if len(words) > 4 else 0
    count = {"scissor": 6, "subpixel": 2, "sorted": 3, "repeated": 2, "boundary": 4, "early": 2}[shape]
    if struct.unpack_from("<i", trace) != (8 if shape == "scissor" else -1,):
        raise AssertionError(f"wrong camera in {frame}")
    if struct.unpack_from("<I", trace, 68) != (count,):
        raise AssertionError(f"missing clip controls in {frame}")
    if shape in ("repeated", "early") and struct.unpack_from("<I", trace, 72 + 64 * count) != (1,):
        raise AssertionError(f"missing repeat source in {frame}")
    covered = sum(a != 0 for a in pixels[3::4])
    if shape == "early":
        # The control precedes its source until step 6. Its transformed
        # width changes immediately, the space between copies one draw later.
        widths = (14, 20, 16, 10, 14, 20, 20, 10, 10, 10, 20, 20)
        if covered != widths[step] * 11:
            raise AssertionError(f"wrong repeat basis during Y sorting in {frame}")
    if shape == "boundary":
        # A scissor rounded past the right edge keeps the active scissor.
        # The spacer resets it only while touching the viewport. The
        # overlay always begins with the whole viewport.
        red = sum(pixel == (255, 0, 0, 255) for pixel in struct.iter_unpack("4B", pixels))
        if red != (1024, 25, 25, 25, 1024, 25, 1024, 1024, 25)[step]:
            raise AssertionError(f"wrong clip after a layer or offscreen item in {frame}")
    if shape == "sorted" and flags == "256":
        # The owner visits the half-pixel edge twice. With Y sorting
        # disabled the window clips its child to its own 5 by 6 pixels.
        if covered != (357, 336, 30, 336, 336, 336, 1024, 1024, 336, 0)[step]:
            raise AssertionError(f"wrong Y-sort clipping in {frame}")
    if flags != "0":
        return
    if shape == "subpixel" and covered != (10, 0, 10, 30, 10, 16, 3, 0, 1024)[step]:
        raise AssertionError(f"wrong rounded bounds in {frame}")
    if shape == "repeated" and step < 2 and covered != (24 * 27, 31 * 31)[step]:
        raise AssertionError(f"wrong repeated bounds in {frame}")
    if shape == "scissor":
        def rgba(x, y):
            pos = (32 * y + x) * 4
            return tuple(pixels[pos:pos + 4])

        if rgba(27, 26) != (255, 0, 255, 255):
            raise AssertionError(f"layer inherited a clip in {frame}")
        if step < 5:
            green = (0, 255, 0, 255)
            red = (255, 0, 0, 255)
            yellow = (255, 255, 0, 255)
            blue = (0, 0, 255, 255)
            panel = (green, green) if step in (1, 2) else (red, yellow)
            if (rgba(8, 9), rgba(8, 17)) != panel or rgba(18, 12) != green or rgba(2, 12) != (green if step == 2 else blue):
                raise AssertionError(f"wrong clip across material or Z changes in {frame}")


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


def check_transfer(frame, trace):
    words = frame.split()
    step = int(words[5]) if len(words) > 5 else 0
    if len(trace) != 328 or struct.unpack_from("<I", trace, 68) != (4,):
        raise AssertionError(f"missing transfer records in {frame}")
    if step < 5:
        return
    slot, marker = list(struct.iter_unpack("<II14f", trace[72:]))[1:3]
    read = words[3] == "read"
    entered = step >= (9 if read else 8)
    rtl = words[2] == "2" and (not read or entered)
    if slot[1] != rtl or marker[1] != (rtl and words[4] == "0"):
        raise AssertionError(f"wrong inherited direction in {frame}")
    if entered:
        expected = -20 if read and rtl else 7
        if slot[2] != expected:
            raise AssertionError(f"wrong slot position after reentry in {frame}")
    elif words[3] == "direct" and slot[9] != (-20 if rtl or step < 7 else 7):
        raise AssertionError(f"wrong detached offset in {frame}")


def check_world(frame, trace, record):
    words = frame.split()
    switch = words[1] == "switch"
    fields = 3 if switch else 4
    step = int(words[fields]) if len(words) > fields else 0
    x, = struct.unpack_from("<f", record)
    header = 80 if words[1] == "view" and words[2] == "16" else 68
    count, = struct.unpack_from("<I", trace, header)
    camera, = struct.unpack_from("<i", trace)
    if words[1] == "offtree":
        if camera != -1 or count != 3:
            raise AssertionError(f"wrong detached scene in {frame}")
        mode, target = words[2], int(words[3])
        # The target of the first read controls which detached ancestors
        # are cached when the slot loses its parent and gains another.
        if mode == "remove":
            cached = 6 if target == 1 else 9
            expected = {5: cached - 2, 6: cached, 7: 17, 8: cached, 11: cached, 12: 18, 14: 14}
        else:
            slot = 20 if mode == "keep" else 17
            cached = 9 if target == 3 else slot + 2
            expected = {4: slot, 5: cached, 7: slot, 8: cached, 9: slot + 1, 11: slot - 3}
        if step in expected and x != expected[step]:
            raise AssertionError(f"wrong detached transform in {frame}")
        return
    alternate = switch and (3 <= step <= 4 or (words[2] == "1" and 1 <= step <= 2))
    if count != 4 or camera != (5 if alternate else 2) or not any(record[35::4]):
        raise AssertionError(f"missing active camera or controls in {frame}")
    if switch:
        if step in (2, 4) and (x > 8) != (words[2] == "1"):
            raise AssertionError(f"wrong camera ancestor cache in {frame}")
    else:
        center, = struct.unpack_from("<f", trace, 28)
        local, = struct.unpack_from("<f", trace, header + 12)
        if 1 <= step <= 6 and (local != 2 or (center > 14) != (step < 4)):
            raise AssertionError(f"wrong camera center after a tiny move in {frame}")
