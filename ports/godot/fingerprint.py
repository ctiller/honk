"""Compare identical canvas command streams on Godot 4.7.2 and Honk Vulkan."""
import argparse
import hashlib
import math
from pathlib import Path
import random
import re
import shutil
import struct
import subprocess
import tempfile
import zlib
if __package__:
    from .container_cases import add_containers, check_containers, write_containers
    from .panel_cases import add_panels, check_panels, write_panels
    from .reference_rect_cases import add_borders, check_borders, write_borders
    from .style_cases import add_styles, check_styles, write_styles
    from .flat_cases import add_flat, check_flat, write_flat
    from .texture_style_cases import add_skins, check_skins, write_skins
    from .theme_cases import add_themes, check_themes, write_themes
    from .nested_theme_cases import add_nested_themes, check_nested_themes, write_nested_themes
    from .nested_theme_cases import add_theme_order, check_theme_order, write_theme_order
    from .theme_cases import add_detached_themes, check_detached_themes, write_detached_themes
    from .shared_style_cases import add_shared_styles, check_shared_styles, write_shared_styles
    from .separator_cases import add_separators, check_separators, write_separators
    from .mixed_cases import add_mixed, check_mixed, write_mixed
    from .mesh_cases import add_curve_cases, add_gradient_cases, add_line_cases, add_material_cases, add_polygon_cases, add_ramp_cases, add_resource_cases, add_mesh_edits, check_meshes
    from .trace_records import RECORD, camera_records, compare, playback_records, operations
    from .sampling_cases import add_sampling_cases, check_sampling
    from .lighting_cases import add_lighting_cases, check_lights, add_points, check_points, write_maps, add_mapped_lights, check_mapped_lights
    from .control_cases import add_control_cases, check_controls
    from .texture_cases import add_texture_cases, check_textures, add_patches
    from .sprite_cases import add_sprite_cases, check_sprites, write_mask, check_picking
    from .nearest_cases import add_nearest_cases, check_nearest
else:
    from container_cases import add_containers, check_containers, write_containers
    from panel_cases import add_panels, check_panels, write_panels
    from reference_rect_cases import add_borders, check_borders, write_borders
    from style_cases import add_styles, check_styles, write_styles
    from flat_cases import add_flat, check_flat, write_flat
    from texture_style_cases import add_skins, check_skins, write_skins
    from theme_cases import add_themes, check_themes, write_themes
    from nested_theme_cases import add_nested_themes, check_nested_themes, write_nested_themes
    from nested_theme_cases import add_theme_order, check_theme_order, write_theme_order
    from theme_cases import add_detached_themes, check_detached_themes, write_detached_themes
    from shared_style_cases import add_shared_styles, check_shared_styles, write_shared_styles
    from separator_cases import add_separators, check_separators, write_separators
    from mixed_cases import add_mixed, check_mixed, write_mixed
    from mesh_cases import add_curve_cases, add_gradient_cases, add_line_cases, add_material_cases, add_polygon_cases, add_ramp_cases, add_resource_cases, add_mesh_edits, check_meshes
    from trace_records import RECORD, camera_records, compare, playback_records, operations
    from sampling_cases import add_sampling_cases, check_sampling
    from lighting_cases import add_lighting_cases, check_lights, add_points, check_points, write_maps, add_mapped_lights, check_mapped_lights
    from control_cases import add_control_cases, check_controls
    from texture_cases import add_texture_cases, check_textures, add_patches
    from sprite_cases import add_sprite_cases, check_sprites, write_mask, check_picking
    from nearest_cases import add_nearest_cases, check_nearest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
VERSION = "4.7.2.stable.official.ed1daf0bf"
IDENTITY = (1, 0, 0, 1, 0, 0)
WHITE, RED, GREEN, BLUE = (1, 1, 1, 1), (1, 0, 0, 1), (0, 1, 0, 1), (0, 0, 1, 1)

def project(godot, work):
    # One source image for both loaders. Exercise every PNG row predictor
    # and split the compressed stream across two physical chunks.
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    scanlines = bytearray()
    previous = bytes(32)
    for y in range(6):
        row = bytes(255 * v for x in range(8) for v in
                    (x % 2, (x + y) % 2, y % 2, int((x + 2 * y) % 5 != 0)))
        scanlines.append(y % 5)
        for i, value in enumerate(row):
            a, b, c = row[i - 4] if i >= 4 else 0, previous[i], previous[i - 4] if i >= 4 else 0
            p = a + b - c
            paeth = min((a, b, c), key=lambda q: abs(p - q))
            pred = (0, a, b, (a + b) // 2, paeth)[y % 5]
            scanlines.append((value - pred) & 255)
        previous = row
    stream = zlib.compress(scanlines)
    (work / "art").mkdir()
    (work / "art/grid.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 8, 6, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", stream[:5]) + chunk(b"IDAT", stream[5:]) + chunk(b"IEND", b""))
    tile = b"\0" + bytes([255, 0, 255, 255]) * 5
    (work / "art/tile.png").write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 5, 3, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(tile * 3)) + chunk(b"IEND", b""))
    write_mask(work, chunk)
    write_maps(work, chunk)
    shutil.copytree(HERE / "fixtures", work, dirs_exist_ok=True)
    write_mixed(work)
    write_containers(work)
    write_separators(work)
    write_panels(work)
    write_borders(work)
    write_styles(work)
    write_shared_styles(work)
    write_flat(work)
    write_skins(work)
    write_themes(work)
    write_nested_themes(work)
    write_theme_order(work)
    write_detached_themes(work)
    # Match --fixed-fps. Otherwise the timer sync adjusts early process
    # deltas to fit a non-integral number of physics ticks.
    (work / "project.godot").write_text('config_version=5\n[application]\nconfig/name="Honk parity"\n'
                                        '[physics]\ncommon/physics_ticks_per_second=8\n')
    run([godot, "--headless", "--path", work, "--import", "--audio-driver", "Dummy"], work)


def cases():
    result = {}
    frames = []

    def node(commands, owner=0, local=IDENTITY, mod=WHITE, own=WHITE,
             visible=True, z=0, relative=True, behind=False, y_sort=False, layer=1, filtering=1, repeat=0):
        flags = (visible | (relative << 1) | (behind << 2) | (y_sort << 4)
                 | (filtering << 5) | (repeat << 7))
        if len(commands) == 1 and isinstance(commands[0], bytes) and commands[0][:4] == struct.pack("<I", 4):
            flags |= 8  # Godot constructs a Sprite2D for this item.
        data = struct.pack("<iiII14fI", owner, z, flags, layer, *local, *mod, *own, len(commands))
        # Each command has a distinct number of floats. Tag the records on
        # the wire so both readers can detect malformed inputs.
        tags = {8: 0, 6: 1, 10: 2}
        return data + b"".join(c if isinstance(c, bytes) else
                               struct.pack(f"<I{len(c)}f", tags[len(c)], *c) for c in commands)

    def scene(name, commands, parent=IDENTITY, local=IDENTITY, tint=WHITE, mod=WHITE,
              own=WHITE, parent_own=WHITE, visible=True, z=0, children=(), y_sort=False,
              layer=1, mask=0xffffffff, snap_transforms=False, snap_vertices=False, edits=(), filtering=1, repeat=0):
        options = snap_transforms | (snap_vertices << 1)
        data = struct.pack("<II14fII", mask, options, *parent, *tint, *parent_own, visible, 1 + len(children))
        root = node(commands, -1, local, mod, own, z=z, y_sort=y_sort, layer=layer, filtering=filtering, repeat=repeat)
        frames.append(name)
        sequence = bytearray(struct.pack("<I", len(edits)))
        for frame, (op, target, a, b) in enumerate(edits, 1):
            frames.append(f"{name} frame {frame} {op} node {target}")
            sequence.extend(struct.pack("<IIii", operations.index(op), target, a, b))
        result[name] = data + root + b"".join(children) + sequence

    shape = [(0, 0, 13, 9, *RED), (6, 4, 9, 11, *GREEN), (1, 1, 3, 2, *BLUE)]
    scene("empty", [])
    scene("overlap", shape)
    scene("reverse", shape[::-1])
    scene("hidden", shape, visible=False)
    scene("parent-self", shape, parent_own=(0, 0, 0, 0))
    scene("draw-transform", [(1, 0, 0, 1, 16, 10), *shape, IDENTITY, *shape])
    scene("triangle", [(1, 2, 24, 7, 10, 28, *BLUE)])
    scene("mixed", [shape[0], (0, 1, -1, 0, 18, 1), (1, 2, 24, 7, 10, 28, *GREEN),
                    IDENTITY, shape[2]], local=(1, 0, 0, 1, 3, 2))
    scene("clip", shape, local=(1, 0, 0, 1, -5, 24))
    scene("reflected", shape, local=(-1, 0, 0, 1, 25, 4))
    scene("nested", shape, parent=(0, 1, -1, 0, 32, 0), local=(2, 0, 0, 1, 1, 3))
    scene("modulation", [(3, 1, 17, 16, *WHITE)], tint=(0.5, 1, 1, 1),
          mod=(1, 0.5, 1, 1), own=(1, 1, 0.25, 1))
    scene("alpha", [(1, 2, 10, 11, 1, 0, 0, 0.5), (4, 5, 19, 16, 0, 0, 1, 0.5)])
    red = [(0, 0, 17, 17, *RED)]
    green = [(2, 2, 19, 19, *GREEN)]
    blue = [(4, 4, 22, 22, *BLUE)]
    scene("siblings", red, children=[node(green), node(blue)])
    scene("behind", red, children=[node(green, behind=True), node(blue, behind=True)])
    scene("relative-z", red, z=3, children=[node(green, z=-1), node(blue, z=1, behind=True)])
    scene("absolute-z", red, z=3, children=[node(green, z=-1), node(blue, z=1, relative=False)])
    scene("z-clamp", red, z=4096, children=[node(green, z=2), node(blue, z=1)])
    scene("subtree", red, children=[node(green), node(blue), node(red, owner=1)])
    scene("hidden-subtree", red, children=[node(green, visible=False), node(blue, owner=1)])
    scene("culled-subtree", red, children=[node(green, mod=(1, 1, 1, 0.005)), node(blue, owner=1)])
    scene("y-alpha-cutoff", red, children=[
        node(green, mod=(1, 1, 1, 0.007), y_sort=True), node(blue, owner=1)])
    for name, group, nested, visible in (("y-alpha", True, True, True), ("y-alpha-hidden", True, True, False),
                                         ("y-alpha-owner", False, True, True), ("y-alpha-leaf", True, False, True)):
        scene(name, red, y_sort=group, children=[
            node(green, mod=(1, 1, 1, 0.005), y_sort=nested, visible=visible),
            node(blue, owner=1, mod=(1, 1, 1, 2))])
    scene("inherited-alpha", red, children=[node(green, mod=(1, 1, 1, 0.5)), node(blue, owner=1)])
    scene("self-alpha", red, children=[node(green, own=(1, 1, 1, 0.5)), node(blue, owner=1)])
    scene("child-transform", red, local=(1, 0, 0, 1, 1, 1), children=[
        node(green, local=(0, 1, -1, 0, 28, 0)), node(blue, owner=1, local=(1, 0, 0, 1, 6, 8))])
    scene("child-tint", red, own=GREEN, children=[
        node([(1, 1, 24, 12, *WHITE)], mod=BLUE, own=RED),
        node([(2, 2, 10, 10, *WHITE)], owner=1)])
    def image(op, reverse=False):
        texels = [RED, GREEN, BLUE, WHITE, (0, 0, 0, 0), BLUE, RED, GREEN]
        if reverse:
            texels.reverse()
        return struct.pack("<III", op, 4, 2) + bytes(
            channel * 255 for texel in texels for channel in texel)

    def texture(dst, src=(0, 0, 4, 2), color=WHITE, reverse=False):
        return image(3, reverse) + struct.pack("<12f", *dst, *src, *color)

    def sprite(centered=True, flip_h=False, flip_v=False, grid=(1, 1), frame=0, offset=(0, 0), region=None):
        flags = centered | (flip_h << 1) | (flip_v << 2) | ((region is not None) << 3)
        return image(4) + struct.pack("<4I6f", flags, *grid, frame, *offset, *(region or (0, 0, 0, 0)))

    scene("texture", [texture((1, 2, 4, 2))])
    scene("nearest", [texture((2, 3, 24, 14))])
    # Probe both sides of interior texel edges and the exact midpoint
    # on non-power-of-two images. Each one-pixel draw spans two rows.
    for height in (3, 5, 6):
        pixels = b"".join(bytes([255 * (i % 2), 0, 255 * (1 - i % 2), 255]) for i in range(height))
        sheet = struct.pack("<III", 3, 1, height) + pixels
        scene(f"texel-edges-{height}", [
            sheet + struct.pack("<12f", x, y, 1, 1, 0, y - 1 + delta, 1, 2, *WHITE)
            for y in range(1, height) for x, delta in enumerate((-1 / 1024, 0, 1 / 1024))])
    scene("region", [texture((0, 1, 20, 10), (1, 0, 2, 1))])
    scene("flip-h", [texture((2, 3, -24, 14))])
    scene("flip-v", [texture((2, 3, 24, 14), (0, 0, 4, -2))])
    scene("double-flip", [texture((2, 3, -24, -14), (0, 0, -4, -2))])
    scene("texture-clip", [texture((-5, 23, 24, 14))])
    scene("texture-transform", [(0, 1, -1, 0, 30, 2), texture((2, 3, 24, 14))])
    scene("texture-tint", [texture((2, 3, 24, 14), color=(1, 1, 0, 1))], own=(0, 1, 1, 1))
    scene("texture-order", [*red, texture((0, 0, 16, 8)), texture((8, 4, 16, 8), reverse=True),
                            (9, 5, 2, 3, *WHITE)], children=[
        node([texture((0, 0, 24, 12))], local=(1, 0, 0, 1, 5, 12))])
    zoom = (6, 0, 0, 6, 16, 16)
    scene("sprite-centered", [sprite()], local=zoom)
    scene("sprite-offset", [sprite(centered=False, offset=(-1, 1))], local=zoom)
    scene("sprite-mirrored", [sprite(flip_h=True, flip_v=True)], local=zoom)
    for scale in (6, 10):
        scene(f"flip-offset-{scale}", [sprite(offset=(0.25, -0.25), flip_h=True)],
              local=(scale, 0, 0, scale, 16, 16))
    scene("sprite-region", [sprite(region=(1, 0, 2, 2))], local=zoom)
    for frame in range(4):
        scene(f"sprite-frame-{frame}", [sprite(grid=(2, 2), frame=frame)], local=zoom)
    scene("sprite-region-grid", [sprite(grid=(2, 1), frame=1, region=(1, 0, 2, 2))], local=zoom)
    scene("sprite-children", red, children=[node([sprite()], local=zoom, behind=True),
          node([sprite(flip_h=True)], local=(0, 4, -4, 0, 15, 13), own=GREEN)])
    def at(y, x=0):
        return (1, 0, 0, 1, x, y)

    scene("y-siblings", red, y_sort=True, children=[node(green, local=at(7)), node(blue, local=at(2))])
    scene("y-parent", red, y_sort=True, children=[node(green, local=at(-4)), node(blue, local=at(-1))])
    scene("y-overrides-behind", red, y_sort=True, children=[node(green, local=at(3), behind=True)])
    scene("y-equal-preorder", red, y_sort=True, children=[
        node(green, local=at(3), y_sort=True), node(blue, local=at(3)), node(red, owner=1)])
    scene("y-near", [], y_sort=True, children=[node(green, local=at(10.00005)), node(blue, local=at(10))])
    scene("y-distinct", [], y_sort=True, children=[node(green, local=at(10.001)), node(blue, local=at(10))])
    scene("y-local", [], local=(1, 0, 0, -1, 0, 32), y_sort=True, children=[
        node(green, local=at(6)), node(blue, local=at(1))])
    scene("y-nested", [], y_sort=True, children=[
        node(red, local=at(7), y_sort=True), node(green, local=at(4)), node(blue, owner=1, local=at(-6))])
    scene("y-subtree", [], y_sort=True, children=[
        node(red, local=at(7)), node(green, local=at(4)), node(blue, owner=1, local=at(-6))])
    scene("y-branch", red, children=[node(green, local=at(4), y_sort=True),
          node(blue, owner=1, local=at(-2)), node(red, owner=1, local=at(-4))])
    scene("y-relative-z", red, z=5, y_sort=True, children=[
        node(green, y_sort=True, z=-2, local=at(5)), node(blue, owner=1, z=1, local=at(2))])
    scene("y-absolute-z", red, z=5, y_sort=True, children=[
        node(green, local=at(-3), relative=False, z=6), node(blue, local=at(2))])
    scene("y-basis", [], y_sort=True, children=[node([], local=(0, 1, -1, 0, 28, 0), y_sort=True),
          node(green, local=at(6)), node(blue, owner=1, local=at(2, 9))])
    scene("y-sprites", [], y_sort=True, children=[node([sprite()], local=zoom),
          node([sprite(flip_h=True)], local=(6, 0, 0, 6, 16, 13), own=GREEN)])
    scene("mask-empty", red, mask=0)
    scene("mask-subtree", red, mask=5, children=[node(green, layer=2), node(blue, owner=1, layer=4)])
    scene("mask-overlap", red, mask=5, children=[node(green, layer=6), node(blue, layer=0)])
    scene("mask-y-group", [], mask=5, y_sort=True, children=[node(red, layer=2, y_sort=True),
          node(green, layer=4), node(blue, owner=1)])
    scene("mask-ancestor", blue, layer=2, mask=2)
    scene("snap-transform", red, parent=at(0.375, 0.625), local=at(0.375, 0.625), snap_transforms=True)
    scene("snap-negative", green, local=at(-1.5, -0.5), snap_transforms=True)
    scene("snap-basis", red, parent=(1.5, 0, 0, 1.5, 1, 1), local=at(1, 1),
          children=[node(green, local=at(1.375, 1.375))], snap_transforms=True)
    scene("snap-y", [], y_sort=True, snap_transforms=True, children=[
        node(green, local=at(2.375)), node(blue, local=at(1.75))])
    scene("snap-sprite", [sprite(grid=(2, 2), frame=1)], local=zoom, snap_transforms=True)
    scene("snap-vertices", [(1.5, 2.5, 13, 10, *GREEN), (0, 0, 19, 4, 12, 19, *BLUE)],
          local=at(0.5, 0.5), snap_vertices=True)
    scene("snap-texture", [texture((1.5, 2.5, 21, 13))], snap_vertices=True)
    scene("snap-both", [(1.5, 1.5, 11, 12, *RED)], parent=at(0.375, 0.375), local=at(0.375, 0.375),
          snap_transforms=True, snap_vertices=True)
    rng = random.Random(0xC4A5)
    scene("many-items", [], children=[
        node([(rng.randrange(24), rng.randrange(24), 8, 8, *rng.choice([RED, GREEN, BLUE]))],
             owner=rng.randrange(i + 1), z=rng.randrange(-3, 4), behind=bool(i % 2))
        for i in range(48)])
    for i in range(8):
        rects = [(rng.randrange(-8, 32), rng.randrange(-8, 32), rng.randrange(1, 20),
                  rng.randrange(1, 20), *rng.choice([WHITE, RED, GREEN, BLUE])) for _ in range(24)]
        scene(f"batch-{i}", rects, local=(1, 0, 0, 1, rng.randrange(-4, 5), rng.randrange(-4, 5)))
    scene("edit-order", red, children=[node(green), node(blue), node(red, owner=1)], edits=[
        ("move", 2, 0, 0), ("move", 2, -1, 0), ("z", 1, 2, 0), ("visible", 1, 0, 0),
        ("visible", 1, 1, 0), ("remove", 1, 0, 0), ("add", 1, 2, 0), ("position", 2, -3, 7)])
    scene("edit-y", [], children=[node(green, local=at(8)), node(blue, local=at(3)), node(red, owner=1)],
          edits=[("y-sort", 0, 1, 0), ("position", 1, 2, 1), ("position", 1, 3, 8),
                 ("move", 1, -1, 0), ("y-sort", 1, 1, 0), ("position", 3, 0, -2), ("y-sort", 0, 0, 0)])
    scene("edit-reparent", [], local=at(2, 1), children=[
        node([], local=(0, 1, -1, 0, 24, 2)), node([], local=(2, 0, 0, 2, 2, 4)),
        node([(0, 0, 6, 4, *RED)], owner=1, local=at(2, 2)), node([sprite()], owner=3, local=at(1, 2))],
        edits=[("reparent", 3, 2, 1), ("position", 2, -2, 6), ("reparent", 3, 1, 0),
               ("reparent", 4, 0, 1), ("position", 4, 16, 17), ("reparent", 3, 0, 1)])
    scene("edit-transform", [(-6, -3, 12, 6, *BLUE)], local=at(16, 16), children=[node(red, local=at(2))],
          edits=[("rotation", 0, 3, 0), ("scale", 0, -2, 1), ("skew", 0, -1, 0),
                 ("position", 0, 13, 17), ("rotation", 0, 0, 0), ("scale", 0, 1, 2),
                 ("skew", 0, 0, 0), ("scale", 0, 0, 1)])
    # Keep three branches and move their leaves repeatedly. Each snapshot
    # depends on all previous edits, including rotations during reparenting.
    rng = random.Random(0x2D47)
    branches = [node([], local=at(3, 4), y_sort=True),
                node([], local=(0, 1, -1, 0, 28, 0)), node([], local=at(6, 1))]
    leaves = [node([(0, 0, 9, 8, *rng.choice([WHITE, RED, GREEN, BLUE]))],
                   owner=1 + i % 3, local=at(rng.randrange(14), rng.randrange(14)))
              for i in range(15)]
    edits = []
    for i in range(96):
        leaf = rng.randrange(4, 19)
        branch = rng.randrange(1, 4)
        edits.append(rng.choice([
            ("position", leaf, rng.randrange(-4, 18), rng.randrange(-4, 18)),
            ("move", leaf, rng.choice([0, -1]), 0),
            ("reparent", leaf, branch, rng.randrange(2)),
            ("visible", leaf, rng.randrange(2), 0),
            ("z", leaf, rng.randrange(-2, 3), 0),
            ("y-sort", branch, rng.randrange(2), 0),
            ("position", branch, rng.randrange(2, 22), rng.randrange(0, 10)),
        ]))
    scene("edit-sequence", [], children=branches + leaves, y_sort=True, edits=edits)

    def string(value):
        data = value.encode("utf-8")
        return struct.pack("<I", len(data)) + data

    for path, target, mask in (("actor", "Frame", 1), ("level", "Layer/Left actor/Frame", 1),
                               ("level", "Layer/Right actor/Frame", 3), ("level", "Overlay", 2),
                               ("overrides", "Wider", 1), ("tint", "Tint", 1), ("sampling", "Tiled", 1)):
        name = f"project {path} {target}"
        frames.append(name)
        visibility = (0, 1) if path == "tint" else ()
        sequence = bytearray(struct.pack("<I", len(visibility)))
        for visible in visibility:
            frames.append(f"{name} visible={visible}")
            sequence.extend(struct.pack("<IIii", operations.index("visible"), 0, visible, 0))
        result[name] = (struct.pack("<II", mask, 4) + string(f"res://{path}.tscn") + string(target)
                        + sequence)
    tick = ("tick", 1, 0)
    edits = [tick] * 12 + [
        ("pause", 0, 0), tick, ("play", 8, 0, ""), ("tick", 3, 0), ("speed", 0, 0), tick,
        ("speed", -8, 0), tick, ("frame", 2, 0), tick, ("seek", 9, 3), ("tick", 8, 0),
        ("stop", 0, 0), ("speed", 8, 0), ("play", -8, 1, "cycle"), ("tick", 10, 0),
        ("play", 8, 0, "once"), tick, tick, tick, tick, ("play", -8, 1, "once"), tick, tick, tick,
        ("play", 8, 0, "once"), ("tick", 4, 0), ("play", 8, 0, ""), tick,
        ("play", 12, 0, "bounce"),
    ] + [tick] * 14 + [
        ("play", -5, 1, "bounce"), ("tick", 9, 0), ("play", 8, 0, "fast"), tick,
        ("play", -8, 1, "once"), ("seek", -3, 4), tick, ("stop", 0, 0),
        ("speed", 0, 0), ("play", -8, 1, ""), ("frame", 0, 0), tick, ("speed", 8, 0), tick,
    ]
    def playback(path, target, snap, commands, suffix=""):
        name = f"playback {target} ({path}){suffix}"
        frames.append(name)
        sequence = bytearray(struct.pack("<I", len(commands)))
        for index, (op, a, b, *args) in enumerate(commands, 1):
            frames.append(f"{name} {index} {op} {a} {b} {args}")
            sequence.extend(struct.pack("<IIii", operations.index(op), 0, a, b))
            if op == "play":
                sequence.extend(string(args[0]))
        result[name] = (struct.pack("<II", 1, 4 | snap) + string(f"res://{path}.tscn")
                        + string(target) + sequence)

    playback("playback", "Player", 1, edits)
    playback("playback", "Still", 0, [("play", -8, 1, ""), tick, tick, ("tick", 6, 0)])
    playback("pulse", ".", 0, [tick] * 5)
    playback("pulse", "Echo", 0, [tick] * 5)
    playback("atlas", "Tiles", 0, [tick] * 6)
    scene("linear", [texture((0, 0, 16, 8))], filtering=2)
    scene("linear-default", [texture((0, 0, 16, 8))], filtering=0)
    # Separate the diagonal weights into red and blue. Green combines
    # the other two. Each pixel samples one pair of interpolation weights.
    corners = struct.pack("<III", 3, 2, 2) + bytes(
        [0, 0, 255, 255, 0, 255, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255])
    for page in range(4):
        scene(f"bilinear-{page}", [
            corners + struct.pack("<12f", i % 32, i // 32, 1, 1, i % 256 / 256 - 0.5,
                                  (i // 256 + 4 * page) / 16 - 0.5, 2, 2, *WHITE)
            for i in range(1024)], filtering=2)
    for mode in (1, 2, 3):
        for filtering in (1, 2):
            scene(f"address-{filtering}-{mode}", [texture((0, 0, 28, 12), (-5, -2, 14, 6))],
                  filtering=filtering, repeat=mode)
    for mode in (1, 2, 3):
        scene(f"boundary-{mode}", [texture((0, 0, 12, 8), (-9, -5, 24, 16))], repeat=mode)
    scene("filter-reparent", [], filtering=2, repeat=2, children=[
        node([], filtering=1, repeat=0), node([], filtering=0, repeat=3),
        node([sprite(centered=False, region=(-3, -1, 10, 4))], owner=1, filtering=0,
             local=(3, 0, 0, 4, 0, 0))], edits=[
        ("reparent", 3, 2, 0), ("reparent", 3, 0, 0), ("reparent", 3, 1, 0)])

    # Stable depth-first IDs in camera.tscn. Reordering and removal must
    # preserve the IDs while changing the order for camera handoffs.
    handoff = [
        ("enabled", 7, 1, 0), ("current", 3, 0, 0), ("position", 3, 35, -8),
        ("position", 3, -8, 35), ("limit", 3, 0, 0), ("current", 2, 0, 0),
        ("move", 6, 0, 0), ("enabled", 2, 0, 0), ("position", 6, 4, -9),
        ("zoom", 6, 8, 8), ("position", 6, 80, 80), ("offset", 6, 3, -5),
        ("current", 7, 0, 0), ("zoom", 7, -4, 4), ("anchor", 7, 0, 0),
        ("enabled", 7, 0, 0), ("enabled", 6, 0, 0), ("enabled", 3, 0, 0),
        ("enabled", 2, 1, 0), ("remove", 1, 0, 0), ("add", 1, 0, 0),
        ("enabled", 3, 1, 0), ("reparent", 2, 0, 1), ("current", 2, 0, 0)]
    tracking = [
        ("position", 1, 10, 10), ("offset", 2, 1, -3), ("zoom", 2, 6, 5),
        ("position", 4, 10, 11), ("rotation", 2, 3, 0), ("ignore", 2, 0, 0),
        ("rotation", 1, -1, 0), ("position", 5, 7, 11), ("rotation", 2, -4, 0),
        ("anchor", 2, 0, 0), ("position", 4, 20, 15), ("zoom", 2, 4, -6),
        ("anchor", 2, 1, 0), ("ignore", 2, 1, 0), ("zoom", 2, 4, 4)]
    cameras = [("handoff", 0, handoff), ("follow", 0, tracking), ("transform", 1, tracking),
               ("vertex", 2, tracking), ("both", 3, tracking)]
    for flags in range(4):
        cameras.append((f"fractional {flags}", flags, [("zoom", 2, 3, 3)]))
    # Rotate both the camera and its nonuniformly scaled parent. A negative
    # determinant moves the reflection to Y when restoring the basis scale.
    rng = random.Random(96211)
    for case in range(6):
        x = rng.choice([2, 3, 6, 7, 8, 10, -5])
        y = rng.choice([2, 3, 5, 6, 8, 10, -7])
        edits = [("zoom", 2, x, y), ("ignore", 2, 0, 0)]
        edits.extend(("rotation", rng.choice([1, 2]), rng.randrange(-12, 13), 0) for _ in range(17))
        cameras.append((f"rotation {case}", 0, edits))
    # An odd solid sprite parented to the camera puts corners on half
    # pixels. Its silhouette isolates geometry from texture addressing.
    turns = []
    for x, y in [(11, 21), (1, -3), (-15, 8), (14, 1), (0, 0), (5, 8)]:
        turns.append(("position", 0, x, y))
        turns.extend(("rotation", 0, angle, 0) for angle in range(-25, 26))
    for flags in range(4):
        cameras.append((f"root {flags}", flags, turns if flags == 2 else []))

    def camera(label, flags, edits, path, queries=b"", *, initial="."):
        name = f"camera {label}"
        frames.append(name)
        data = struct.pack("<II", 1, 12 | flags) + string(f"res://{path}.tscn") + string(initial)
        sequence = bytearray(struct.pack("<I", len(edits)))
        for index, (op, target, a, b) in enumerate(edits, 1):
            frames.append(f"{name} {index} {op} node {target}")
            sequence.extend(struct.pack("<IIii", operations.index(op), target, a, b))
        result[name] = data + queries + sequence

    for label, flags, edits in cameras:
        camera(label, flags, edits, "root_camera" if label.startswith("root ") else "camera")

    # Opposite parent and child rotations cancel in the combined model
    # matrix. A half-pixel rectangle reveals rounding before cancellation.
    for angle, y in [(1.5, 21), (2.625, 18)]:
        c, s = math.cos(angle), math.sin(angle)
        scene(f"inverse-{angle}", [], parent=(c, s, -s, c, 7, y), local=(c, -s, s, c, 0, 0),
              children=[node([(-3.5, -3.5, 7, 7, *RED)])], snap_vertices=True, mask=1)
    camera("distant", 0, [], "distant")
    camera("limit sum", 0, [], "limit_sum")

    pause = ("wait", 1, 0, 0)
    follow = [("position", 1, 13, 14), ("position", 1, 20, 17), pause, ("position", 1, 7, 4), pause,
              ("rotation", 1, 23, 0), ("rotation", 1, -20, 0), pause, ("position", 1, 14, 9),
              ("position", 1, 40, -16), pause, ("position", 1, -20, 55), pause, pause,
              ("position", 1, 16, 16), ("rotation", 1, 4, 0), pause, pause, pause]
    for label, flags, edits in [("motion", 16, follow), ("motion limits", 17, follow), ("motion offsets", 18, follow),
                                 ("motion spin", 19, follow)]:
        camera(label, flags, edits, label.replace(" ", "_"))
    camera("tree order", 0, [
        ("enabled", 2, 0, 0), ("enabled", 2, 1, 0), ("move", 3, 0, 0),
        ("current", 2, 0, 0), ("reparent", 2, 3, 1), ("remove", 2, 0, 0),
        ("add", 2, 1, 0), ("enabled", 3, 0, 0)], "order")
    camera("motion toggle", 17, [("ignore", 1, 1, 0), ("ignore", 1, 0, 0),
                               ("offset", 1, 3, -2), ("anchor", 1, 0, 0)], "motion_rotate")
    camera("motion zoom", 17, [("zoom", 1, 8, 8), ("zoom", 1, 8, 8), pause], "motion_rotate")
    camera("motion setting", 17, [("position", 1, 29, 15), ("limit", 1, 0, 0),
                                 ("offset", 1, 3, 1), ("zoom", 1, 3, 3), pause], "motion_limit")
    camera("motion margin", 17, [("position", 1, -20, 15), ("position", 1, 6, 15)], "motion_drag")

    # Mix setters with tick-only frames. Rotation smoothing can land on
    # angles where a one-bit difference in the basis changes the trace.
    rng = random.Random(4619)
    for index, path in enumerate(["motion_rotate", "motion_limit", "motion_limits", "motion_offsets",
                                  "motion", "motion_drag", "motion_spin"]):
        edits = []
        for _ in range(68):
            a, b = rng.randint(-24, 24), rng.randint(-24, 24)
            edits.append(rng.choice([
                ("position", 1, a, b), ("position", 1, b + 10, a + 10), ("rotation", 1, a, 0),
                ("zoom", 1, rng.choice([4, 6, 3, -5, 8]), rng.choice([4, 3, 5, 7])),
                ("offset", 1, a, b), ("ignore", 1, a & 1, 0), ("anchor", 1, b & 1, 0),
                ("limit", 1, a & 1, 0), pause]))
        camera(f"motion mix {index}", 16 | (index % 4), edits, path)
    camera("motion pending", 16, [
        ("anchor", 0, 0, 0), ("drag-x", 0, 2, 0), ("drag-x", 0, 4, 0), ("anchor", 0, 1, 0),
        ("drag-y", 0, -4, 0), ("anchor", 0, 0, 0), ("drag-y", 0, -2, 0), ("drag-y", 0, -4, 0),
        ("anchor", 0, 1, 0)], "motion_pending")
    camera("motion reselect", 16, [
        ("position", 0, 16, 0), ("current", 0, 0, 0), ("wait", 0, 0, 0)], "motion_reselect")
    # The first product is a halfway case. A tiny second term can
    # decide its rounding even when binary64 addition loses the term.
    tie = (1.0000007152557373, 0, 2**-60, 1, 0.4999961853027344, 0)
    scene("halfway probe", [], local=tie, snap_vertices=True)
    scene("halfway edge", [(5, -3, 8, 12, *RED)], local=tie, snap_vertices=True)

    # CanvasLayer boundaries break parent visibility, tint and Z inheritance.
    # Keep probing the original handles after changing siblings and parents.
    stacking = [
        ("layer", 5, -2, 0), ("layer", 3, 2, 0), ("layer", 5, 2, 0),
        ("move", 5, 0, 0), ("move", 5, -1, 0), ("visible", 7, 0, 0),
        ("visible", 7, 1, 0), ("visible", 0, 0, 0), ("visible", 5, 0, 0),
        ("visible", 3, 0, 0), ("visible", 5, 1, 0), ("visible", 0, 1, 0),
        ("visible", 3, 1, 0), ("layer", 3, -1, 0), ("layer", 5, 0, 0),
        ("reparent", 6, 3, 1), ("reparent", 2, 5, 1), ("reparent", 6, 0, 1),
        ("reparent", 2, 0, 0), ("reparent", 5, 2, 1), ("wait", 9, 0, 0),
        ("remove", 5, 0, 0), ("add", 5, 0, 0), ("position", 1, 20, 10)]
    camera("layers", 0, stacking, "layers")
    follow_layer = [
        ("wait", 2, 0, 0), ("position", 1, 9, 13), ("wait", 2, 0, 0),
        ("ratio", 0, 12, 0), ("zoom", 1, 6, 3), ("wait", 2, 0, 0),
        ("follow", 0, 0, 0), ("layer-offset", 0, -3, 7), ("scale", 0, 1, 1),
        ("rotation", 0, -2, 0), ("ratio", 0, 6, 0), ("follow", 0, 1, 0),
        ("visible", 0, 0, 0), ("wait", 4, 0, 0), ("visible", 0, 1, 0),
        ("layer", 3, -1, 0), ("reparent", 2, 3, 1), ("wait", 4, 0, 0)]
    for flags in range(4):
        camera(f"layers follow {flags}", flags, follow_layer, "hud")
        rng = random.Random(2143 + flags)
        edits = [("ignore", 1, 0, 0), ("follow", 3, 1, 0), ("ratio", 3, 4, 0)]
        for _ in range(52):
            x, y = rng.randint(-8, 8), rng.randint(-8, 8)
            edits.append(rng.choice([
                ("position", 1, x + 14, y + 14), ("rotation", 1, x, 0),
                ("layer-offset", 0, x, y), ("ratio", 0, rng.choice([3, 4, 8, 9, 12, -4]), 0),
                ("rotation", 0, x, 0), ("wait", 2, 0, 0), ("layer", 3, x, 0),
                ("follow", 0, x & 1, 0), ("ratio", 3, rng.choice([4, 6, 8]), 0)]))
        camera(f"layers mix {flags}", flags, edits, "hud")
    camera("parallax grid", 32, [
        ("repeat-times", 0, 2, 0), ("repeat-times", 0, 0, 0), ("repeat-size", 0, -3, 6),
        ("repeat-size", 0, 0, 0), ("auto", 0, -8, 2), ("wait", 0, 0, 0),
        ("repeat-size", 0, 8, 0), ("screen", 0, 5, -13), ("scale", 0, -1, 2),
        ("repeat-times", 0, 4, 0), ("scroll", 0, -7, -9), ("rotation", 0, 3, 0),
        ("auto", 0, 0, 0), ("wait", 1, 0, 0)], "parallax_grid")
    steps = [
        ("wait", 2, 0, 0), ("position", 1, 20, 26), ("wait", 5, 0, 0),
        ("position", 1, 37, -7), ("position", 1, -9, 38), ("position", 1, 16, 16),
        ("offset", 1, -1, 3), ("zoom", 1, 5, 6), ("ignore", 1, 0, 0),
        ("rotation", 1, -2, 0), ("rotation", 2, 3, 0), ("scale", 2, 1, -1),
        ("auto", 2, 0, 0), ("scroll-scale", 2, 3, 1), ("follow-view", 2, 0, 0),
        ("wait", 2, 0, 0), ("scroll", 2, -4, 2), ("ignore-camera", 8, 0, 0),
        ("repeat-size", 8, 11, 0), ("screen", 8, 1, 2), ("auto", 8, 0, -5),
        ("begin", 5, -2, 0), ("end", 5, 36, 37), ("wait", 6, 0, 0),
        ("visible", 5, 0, 0), ("position", 1, 12, 11), ("visible", 5, 1, 0),
        ("reparent", 3, 5, 1), ("reparent", 4, 8, 0), ("repeat-size", 5, 0, 0)]
    for flags in range(4):
        camera(f"parallax follow {flags}", 32 | flags, steps, "parallax")
        camera(f"motion parallax {flags}", 48 | flags, [
            ("rotation", 1, 3, 0), ("position", 1, 19, 7), ("wait", 4, 0, 0),
            ("position", 1, 21, 17), ("repeat-size", 3, 0, 0), ("wait", 4, 0, 0),
            ("rotation", 1, -2, 0), ("repeat-size", 3, 10, 11), ("wait", 3, 0, 0),
            ("repeat-times", 3, 2, 0), ("wait", 4, 0, 0)], "parallax_motion")
        rng = random.Random(7811 + flags)
        edits = []
        for _ in range(80):
            x, y = rng.randint(-12, 12), rng.randint(-12, 12)
            p = rng.choice([2, 5, 8])
            edits.append(rng.choice([
                ("position", 1, 14 + x, 18 + y), ("offset", 1, x, y), ("rotation", p, x, 0),
                ("repeat-times", p, x % 6, 0), ("repeat-size", p, x, y), ("auto", p, x, y),
                ("follow-view", p, x & 1, 0), ("ignore-camera", p, y & 1, 0),
                ("screen", p, x, y), ("scroll", p, x, y), ("scroll-scale", p, x, y),
                ("auto", p, 0, 0), ("wait", p, 0, 0), ("begin", p, x, y),
                ("end", p, 36 + x, 36 + y)]))
        camera(f"parallax mix {flags}", flags | 32, edits, "parallax")
    camera("parallax return", 32, [
        ("scroll-scale", 8, 4, 4), ("remove", 7, 0, 0), ("add", 7, 0, 0),
        ("auto", 2, 0, 0), ("scroll-scale", 2, -3, 6), ("move", 2, 0, 0),
        ("remove", 2, 0, 0), ("add", 2, 0, 0), ("remove", 5, 0, 0),
        ("wait", 1, 0, 0), ("add", 5, 0, 0), ("reparent", 2, 7, 0),
        ("reparent", 2, 0, 1), ("wait", 3, 0, 0)], "parallax")
    camera("parallax detached", 32, [
        ("remove", 7, 0, 0), ("wait", 7, 0, 0), ("layer-offset", 7, 6, 8), ("wait", 8, 0, 0),
        ("follow", 7, 1, 0), ("ratio", 7, 4, 0), ("position", 1, 15, 11), ("wait", 7, 0, 0),
        ("wait", 8, 0, 0), ("add", 7, 0, 0), ("wait", 8, 0, 0)], "parallax")
    feedback = [("wait", 0, 0, 0), ("position", 1, 13, 9), ("wait", 2, 0, 0),
                ("offset", 1, 1, -3), ("zoom", 1, 3, 6), ("wait", 1, 0, 0),
                ("scroll", 0, 3, -4), ("wait", 2, 0, 0)]
    for flags in range(4):
        camera(f"parallax camera {flags}", 32 | flags, feedback, "parallax_camera")
        camera(f"motion parallax camera {flags}", 48 | flags, feedback, "parallax_camera")
        camera(f"parallax reenter {flags}", 32 | flags, [
            ("remove", 1, 0, 0), ("add", 1, 0, 0), ("wait", 1, 0, 0),
            ("enabled", 1, 0, 0), ("enabled", 1, 1, 0), ("wait", 2, 0, 0)], "parallax_camera")
        camera(f"parallax rotate {flags}", 32 | flags, [
            ("wait", 0, 0, 0), ("rotation", 1, 10, 0), ("wait", 1, 0, 0),
            ("rotation", 1, -5, 0), ("position", 1, 11, 13), ("wait", 2, 0, 0)], "parallax_rotate")
        camera(f"parallax select {flags}", 32 | flags, [
            ("current", 3, 0, 0), ("wait", 3, 0, 0), ("current", 1, 0, 0),
            ("enabled", 1, 0, 0), ("wait", 3, 0, 0), ("current", 3, 0, 0)], "parallax_select")
        camera(f"parallax assign {flags}", 32 | flags, [
            ("wait", 1, 0, 0), ("enabled", 1, 0, 0), ("wait", 3, 0, 0),
            ("enabled", 1, 1, 0), ("current", 1, 0, 0), ("remove", 1, 0, 0),
            ("wait", 3, 0, 0), ("add", 1, 0, 0)], "parallax_select")
        camera(f"parallax reparent {flags}", 32 | flags, [
            ("reparent", 1, 2, 0), ("wait", 1, 0, 0), ("reparent", 1, 0, 0),
            ("position", 1, 13, 18), ("reparent", 1, 2, 1), ("wait", 2, 0, 0),
            ("reparent", 1, 0, 1), ("wait", 1, 0, 0)], "parallax")
        camera(f"parallax autoscroll {flags}", 32 | flags, [
            ("repeat-size", 2, 8, 10), ("auto", 2, 2, 3), ("current", 3, 0, 0),
            ("wait", 3, 0, 0), ("current", 1, 0, 0), ("current", 3, 0, 0),
            ("wait", 3, 0, 0)], "parallax_select")
        for prop, change in (("position", ("position", 1, 8, 10)), ("autoscroll", ("auto", 0, 1, 0))):
            camera(f"parallax write {prop} {flags}", 32 | flags, [
                change, ("wait", 0, 0, 0), change, ("wait", 1, 0, 0), ("scale", 1, 1, 1),
                ("rotation", 1, 4, 0), ("skew", 1, 0, 0), ("position", 2, 10, 13),
                ("scale", 0, 1, 1), ("rotation", 0, 0, 0), ("wait", 1, 0, 0)], "parallax_rotate")
    add_polygon_cases(camera)
    add_nearest_cases(scene)
    add_line_cases(camera, scene)
    add_gradient_cases(camera)
    add_curve_cases(camera)
    add_ramp_cases(camera, playback, tick)
    add_resource_cases(camera, playback, tick)
    add_material_cases(camera)
    add_control_cases(camera)
    add_containers(camera)
    add_separators(camera)
    add_panels(camera)
    add_borders(camera)
    add_styles(camera)
    add_shared_styles(camera)
    add_flat(camera)
    add_skins(camera)
    add_themes(camera)
    add_nested_themes(camera)
    add_theme_order(camera)
    add_detached_themes(camera)
    for keep in (0, 1):
        camera(f"motion reentry {keep}", 16, [
            ("reparent", 1, 2, keep), ("wait", 1, 0, 0),
            ("reparent", 1, 0, keep), ("wait", 1, 0, 0)], "motion_reentry")
        camera(f"motion reentry move {keep}", 16, [
            ("reparent", 1, 2, keep), ("position", 1, -2, -2),
            ("wait", 1, 0, 0), ("wait", 1, 0, 0)], "motion_reentry")
    add_texture_cases(camera)
    add_sprite_cases(camera)
    add_sampling_cases(camera)
    add_lighting_cases(camera)
    add_points(camera)
    add_mapped_lights(camera)
    add_patches(camera)
    add_mesh_edits(camera)
    add_mixed(camera)
    return result, frames

def run(command, cwd, *, timeout=240):
    proc = subprocess.run(command, cwd=cwd, capture_output=True, timeout=timeout)
    if proc.returncode or proc.stderr or b"Validation Error" in proc.stdout or b"VUID-" in proc.stdout:
        raise RuntimeError(f"{command} exited {proc.returncode}\n{proc.stdout!r}\n{proc.stderr!r}")
    return proc.stdout


def reference(godot, work, corpus, index, commands):
    oracle = work / f"godot-{index}.bin"
    trace = work / f"trace-{index}.bin"
    cameras = work / f"cameras-{index}.bin"
    log = run([godot, "--verbose", "--gpu-index", str(index), "--rendering-method", "mobile",
               "--rendering-driver", "vulkan", "--audio-driver", "Dummy", "--resolution", "64x64",
               "--disable-vsync", "--fixed-fps", "8", "--path", work, "--script", HERE / "oracle.gd", "--",
               work / "cases.bin", oracle, trace, cameras], work).decode()
    names = [line.removeprefix("Adapter=") for line in log.splitlines() if line.startswith("Adapter=")]
    if len(names) != 1 or not names[0] or f"Using Device #{index}:" not in log:
        raise RuntimeError(f"could not identify Godot Vulkan device {index}\n{log}")
    supported = re.findall(r"^\s*#(\d+): (.+) - Supported,", log, re.MULTILINE)
    ref = oracle.read_bytes()
    if len(ref) != RECORD * len(corpus) or ref[RECORD + 32:RECORD + 36] != bytes([255, 0, 0, 255]):
        raise AssertionError("incomplete or blank Godot readback")
    check_nearest(corpus, ref, RECORD)
    check_meshes(corpus, ref, RECORD)
    for i, frame in enumerate(corpus):
        if frame.startswith("project ") and not any(ref[i * RECORD + 35:(i + 1) * RECORD:4]):
            raise AssertionError(f"empty resource fixture {frame}")
        if frame == "project tint Tint":
            shown, hidden, restored = (ref[j * RECORD + 32:(j + 1) * RECORD] for j in range(i, i + 3))
            if shown == hidden or restored != shown:
                raise AssertionError("CanvasModulate visibility did not change and restore the frame")
    records = playback_records(corpus, trace.read_bytes())
    images = {ref[i * RECORD + 32:(i + 1) * RECORD] for i, frame in enumerate(corpus)
              if frame.startswith("playback Player")}
    if len(images) != 3:
        raise AssertionError("expected two different images and an empty animation frame")
    print(f"Godot {VERSION} device {index} {names[0]} {hashlib.sha256(ref).hexdigest()}", flush=True)
    views = camera_records(corpus, cameras.read_bytes(), commands)
    # The center rounds to -2. The target distinguishes the query from
    # the deferred update. Moving into the dead zone retains that update.
    for frame, data in views.items():
        if frame.startswith("camera motion reentry "):
            expected = -2.0 if " reparent " in frame else -2.0 - 3 * 2 ** -22
            if struct.unpack_from("<4f", data, 28) != (-2, -2, expected, expected):
                raise AssertionError(f"wrong camera update count in {frame}")
    check_controls(corpus, views, ref, RECORD)
    check_containers(corpus, views, ref, RECORD)
    check_separators(corpus, views, ref, RECORD)
    check_panels(corpus, views, ref, RECORD)
    check_borders(corpus, views, ref, RECORD)
    check_styles(corpus, views, ref, RECORD)
    check_shared_styles(corpus, views, ref, RECORD)
    check_flat(corpus, views, ref, RECORD)
    check_skins(corpus, views, ref, RECORD)
    check_themes(corpus, views, ref, RECORD)
    check_nested_themes(views)
    check_theme_order(views)
    check_detached_themes(views)
    check_textures(corpus, views, ref, RECORD)
    check_sprites(corpus, ref, RECORD)
    check_picking(views)
    check_sampling(views, corpus, ref, RECORD)
    check_lights(corpus, ref, RECORD)
    check_points(corpus, views, ref, RECORD)
    check_mapped_lights(corpus, views, ref, RECORD)
    check_mixed(corpus, views, ref, RECORD)
    handoffs = {struct.unpack_from("<i", data)[0] for frame, data in views.items()
                if not frame.startswith("camera clipping ")}
    if handoffs != {-1, 0, 1, 2, 3, 5, 6, 7, 11, 12}:
        raise AssertionError("missing camera handoff")
    edge = corpus.index("camera root 2") * RECORD + 32 + (20 * 32 + 24) * 4
    if ref[edge:edge + 4] != bytes([255, 0, 255, 255]):
        raise AssertionError("missing rotated sprite edge")
    grid = corpus.index("camera parallax grid")
    coverage = [sum(alpha != 0 for alpha in ref[i * RECORD + 35:(i + 1) * RECORD:4])
                for i in range(grid, grid + 5)]
    if coverage != [240, 135, 60, 30, 15]:
        raise AssertionError(f"unexpected parallax grid coverage: {coverage}")
    first = corpus.index("camera layers")
    center = 32 + (16 * 32 + 16) * 4
    colors = [ref[i * RECORD + center:i * RECORD + center + 4] for i in range(first, first + 6)]
    red, blue, magenta = (bytes.fromhex(c) for c in ("ff0000ff", "0000ffff", "ff00ffff"))
    if colors != [red, blue, magenta, red, magenta, red]:
        raise AssertionError("missing canvas stacking or sibling changes")
    images = {ref[i * RECORD + 32:(i + 1) * RECORD] for i, frame in enumerate(corpus)
              if frame.startswith("camera ")}
    if len(images) < 4:
        raise AssertionError("expected distinct camera views")
    return names[0], (ref, records, views), supported


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--opt", type=int, choices=range(3), action="append")
    parser.add_argument("--device", type=int, action="append")
    args = parser.parse_args()
    if any(not 0 <= d <= 0xffffffff for d in args.device or []):
        parser.error("device indices must fit in u32")
    compiler, godot = args.honkc.resolve(), args.godot.resolve()
    corpus, frames = cases()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        project(godot, work)
        (work / "cases.bin").write_bytes(struct.pack("<I", len(corpus)) + b"".join(corpus.values()))
        # Godot orders adapters independently of the native Vulkan loader.
        name, ref, supported = reference(godot, work, frames, 0, corpus)
        references = {name: ref}
        for opt in args.opt or range(3):
            exe = work / "canvas.exe"
            run([compiler, "build", "--trust=unverified", f"-O{opt}", "--no-debug", HERE / "fingerprint.honk", "-o", exe], ROOT)
            for device in args.device or [0, 1]:
                (work / "device.bin").write_bytes(struct.pack("<I", device))
                output = work / "honk.bin"
                output.unlink(missing_ok=True)
                trace = work / "playback.bin"
                trace.unlink(missing_ok=True)
                cameras = work / "camera.bin"
                cameras.unlink(missing_ok=True)
                adapter = work / "adapter.txt"
                adapter.unlink(missing_ok=True)
                # As for mesh rendering, shared adapters can take over
                # four minutes to compile pipelines and replay all frames.
                run([exe], work, timeout=720)
                name = adapter.read_text(encoding="utf-8")
                matches = [int(i) for i, desc in supported if desc.endswith(" " + name)]
                if not name or len(matches) != 1:
                    raise RuntimeError(f"ambiguous or missing Godot adapter {name!r} in {supported}")
                if name not in references:
                    actual, ref, _ = reference(godot, work, frames, matches[0], corpus)
                    if name != actual:
                        raise RuntimeError(f"Godot selected {actual!r}, expected {name!r}")
                    references[name] = ref
                for stage in ("vertex", "fragment"):
                    run(["spirv-val", "--target-env", "vulkan1.1", work / f"{stage}.spv"], work)
                got = output.read_bytes()
                expected, records, views = references[name]
                actual = camera_records(frames, cameras.read_bytes(), corpus)
                for frame, data in views.items():
                    if actual[frame] != data:
                        raise AssertionError(f"{frame} view Godot={data.hex()} Honk={actual[frame].hex()}")
                actual = playback_records(frames, trace.read_bytes())
                for frame, data in records.items():
                    if actual[frame] != data:
                        raise AssertionError(f"{frame} state and signals Godot={data.hex()} Honk={actual[frame].hex()}")
                compare(frames, expected, got)
                print(f"PASS -O{opt} device {device} {name} {len(corpus)} scenes {len(frames)} exact frames "
                      f"{len(records)} playback observations {len(views)} camera observations "
                      f"{hashlib.sha256(got).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
