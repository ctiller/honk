"""Compare standalone Honk scene builds with their source projects in Godot."""
import argparse
import ctypes as c
import json
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import tempfile
import time
import zlib

from editor_fingerprint import await_surface, pixel, wait_until
from project_theme_cases import write_project_themes
from hidden_desktop import H, check, child, kernel, run_hidden, user
from inspect_fingerprint import ROOT, VERSION, compare, payload, project, reference, run, unpack

CASES = [("harbor", 240, 144, 2), ("level", 47, 36, 2), ("primitive/stage", 192, 128, 3)]


# A cycle longer than the 15-tick interactive catch-up limit distinguishes
# a single Right press from an accidental batch of 2 through 15 steps.
PERIOD = 17


def controls(win, width, height, sequence):
    def center(frame):
        pos = (frame.height // 2 * frame.width + frame.width // 2) * 4
        return int.from_bytes(frame.pixels[pos:pos + 3], "little")

    colors = [center(s) for s in sequence]
    if len(set(colors)) != PERIOD:
        raise ValueError("expected distinct step colors from Godot")
    x, y = width // 2, height // 2

    def cycling():
        # Observe continuing playback even when the display skips ticks.
        seen = set()

        def changed():
            color = pixel(win, x, y)
            if color in colors:
                seen.add(color)
            return len(seen) >= 6

        wait_until(changed)

    cycling()
    check(user.PostMessageW(win, 256, 32, 0))  # Space
    time.sleep(0.25)
    frozen = pixel(win, x, y)
    end = time.monotonic() + 2
    while time.monotonic() < end:
        if pixel(win, x, y) != frozen:
            raise ValueError("sprite changed while paused")
        time.sleep(0.025)
    if frozen not in colors:
        raise ValueError(f"unexpected paused color {frozen:x}")
    # Compare every individual Right press to the next Godot sample.
    for _ in range(6):
        check(user.PostMessageW(win, 256, 39, 0))
        frozen = colors[(colors.index(frozen) + 1) % PERIOD]
        wait_until(lambda: pixel(win, x, y) == frozen)
        time.sleep(0.1)
        if pixel(win, x, y) != frozen:
            raise ValueError("Right skipped a frame")
    check(user.PostMessageW(win, 256, 32, 0))
    cycling()


def native(exe, snapshot, device, sequence=None):
    # Sample the sky well away from edges, after scaling and letterboxing.
    color = int.from_bytes(snapshot.pixels[:3], "little")
    with child([exe, *device], exe.parent) as proc:
        def opened():
            if kernel.WaitForSingleObject(proc, 0) == 0:
                raise ValueError("player stopped before first paint")
            window = H(user.FindWindowW(None, snapshot.path))
            return window and user.IsWindowVisible(window)

        wait_until(opened, seconds=720)
        win = H(user.FindWindowW(None, snapshot.path))
        area = w.RECT()
        check(user.GetClientRect(win, c.byref(area)))
        width, height = area.right, area.bottom
        if width < 820 or height < 640:
            raise ValueError(f"player client area too small: {width}x{height}")
        scale = min(width / snapshot.width, height / snapshot.height)
        x = int(width / 2 - snapshot.width * scale * 0.45)
        y = int(height / 2 - snapshot.height * scale * 0.45)
        await_surface(win, x, y, color)
        if sequence is not None:
            controls(win, width, height, sequence)
        check(user.PostMessageW(win, 16, 0, 0))
        if kernel.WaitForSingleObject(proc, 5000) != 0:
            raise TimeoutError("closing player")
        code = w.DWORD()
        check(kernel.GetExitCodeProcess(proc, c.byref(code)))
        if code.value:
            raise ValueError(f"player exit {code.value}")


def failures(builder, source, output):
    original = output.read_bytes()
    for flags, code in [
        (["--scene", "res://missing.tscn"], 3),
        (["--scene", "res://../outside.tscn"], 2),
        (["--scene", "res://bad.tscn"], 3),
        (["--size", "0", "9"], 2),
        (["--size", "9", "4097"], 2),
        (["--size", "8"], 2),
        (["--3d", "--3d"], 2),
    ]:
        result = subprocess.run([builder, "build", source, output, *flags], cwd=ROOT,
                                timeout=30, capture_output=True)
        if result.returncode != code or not result.stderr or output.read_bytes() != original:
            raise ValueError(f"failed build replaced output or wrong diagnostic: {result}")
    for ext in [".exe", ".tscn"]:
        other = output.with_name("unrelated" + ext)
        other.write_bytes(b"preserve")
        result = subprocess.run([builder, "build", source, other], cwd=ROOT, timeout=30, capture_output=True)
        if not result.returncode or not result.stderr or other.read_bytes() != b"preserve":
            raise ValueError(f"did not protect {other}")


def protect_files(builder, project, work):
    # A cached executable may be corrupt or the wrong tool. Check in
    # an isolated tree so the installed player is never touched here.
    local = work / "build"
    local.mkdir()
    destination = work / "unrelated.exe"
    player = (ROOT / "build/honk-player-x64.exe").read_bytes()
    damaged = bytearray(player)
    damaged[len(player) // 2] ^= 1
    malformed = b"!"
    trailer = zlib.crc32(malformed).to_bytes(4, "little") + len(malformed).to_bytes(8, "little") + b"HonkSc02"
    for original in (b"MZjunk" + (1).to_bytes(8, "little") + b"HonkSc01", player + malformed + trailer):
        destination.write_bytes(original)
        result = subprocess.run([builder, "build", project, destination], cwd=ROOT, capture_output=True, timeout=30)
        if result.returncode != 3 or not result.stderr or destination.read_bytes() != original:
            raise ValueError(f"accepted an unrelated destination: {result}")
    for image in (b"MZ", builder.read_bytes(), damaged):
        (local / "honk-player-x64.exe").write_bytes(image)
        output = work / "invalid-template.exe"
        result = subprocess.run([builder, "build", project, output], cwd=work, capture_output=True, timeout=30)
        if result.returncode != 3 or not result.stderr or output.exists():
            raise ValueError(f"accepted a broken player: {result}")


def settings(builder, source, output, godot):
    config = source / "project.godot"
    saved = config.read_bytes()
    expected = output.read_bytes()
    def check_settings():
        script = Path(__file__).with_name("build_settings.gd").resolve()
        log = run([godot, "--headless", "--path", source, "--script", script], source)
        result, = [json.loads(line.split(b"=", 1)[1]) for line in log.splitlines()
                   if line.startswith(b"BuildSettings=")]
        if result != ["res://harbor.tscn", 240, 144]:
            raise ValueError(f"unexpected Godot settings: {result}")
        run([builder, "build", source, output], ROOT)
        if output.read_bytes() != expected:
            raise ValueError(f"package disagrees with Godot settings: {config.read_text()}")

    for section, display in (("application/run", "display/window/size"),
                             ("application", "display/window"), ("", "")):
        def key(section, path):
            if not section:
                return path
            return f"[{section}]\n" + path.removeprefix(section + "/")

        scene = key(section, "application/run/main_scene")
        width = key(display, "display/window/size/viewport_width")
        height = "display/window/size/viewport_height".removeprefix(display + "/")
        config.write_text(f'{scene}="res://harbor.tscn"\n{width}=240\n{height}=144\n')
        check_settings()
    config.write_text("""config_version=5
[application/run]
main_scene="res://level.tscn"
main_scene.windows="res://harbor.tscn"
[display/window]
size/viewport_width.linux=57
size/viewport_width.windows=17
size/viewport_width.windows=240
size/viewport_width.pc=59
size/viewport_width=63
size/viewport_height=67
size/viewport_height.x86_64=144
""")
    check_settings()
    config.write_text("""config_version=5
[application]
run/main_scene="res://level.tscn"
[]
run/main_scene="res://harbor.tscn"
run/main_scene.windows=null
[display/window/size]
viewport_width=240
viewport_width.windows=19
viewport_width.windows=null
viewport_height=76
viewport_height.windows=null
viewport_height.pc=144
viewport_height.windows=77
""")
    check_settings()
    config.write_bytes(saved)


def invalid_player(exe, work):
    page = work / "previous.html"
    page.write_bytes(b"keep")
    broken = work / "broken.exe"
    bad_tag = work / "bad-tag.exe"
    bad_tag.write_bytes(exe.read_bytes()[:-1] + b"?")
    damaged = bytearray(exe.read_bytes())
    damaged[-21] ^= 1
    broken.write_bytes(damaged)
    for image, flags, code in [(bad_tag, [], 3), (broken, [], 3),
                               (exe, ["--frame", "-1"], 2), (exe, ["--frame", "3601"], 2),
                               (exe, ["--frame", "+1"], 2), (exe, ["--frame", "1.0"], 2), (exe, ["--frame"], 2),
                               (exe, ["--device", "4097"], 2), (exe, ["--unknown"], 2)]:
        result = run_hidden([image, "--snapshot", page, *flags], work, 30)
        if result.returncode != code or not result.stderr or page.read_bytes() != b"keep":
            raise ValueError(f"unexpected player failure behavior: {result}")


def package(builder, source, work, godot):
    config = source / "project.godot"
    config.write_text(config.read_text().replace("[application]", '[application]\nrun/main_scene="res://harbor.tscn"')
                      + "[display]\nwindow/size/viewport_width=240\nwindow/size/viewport_height=144\n")
    sentinel = b"unreferenced-project-content"
    (source / "extra.txt").write_bytes(sentinel)
    (source / "bad.tscn").write_text('[gd_scene format=3]\n[node name="Bad" type="NoSuchNode"]\n')
    outputs = []
    for index, (scene, width, height, mode) in enumerate(CASES):
        output = work / f"Demo Ａ {index}.exe"
        args = [builder, "build", source, output]
        if index:
            args += ["--scene", f"res://{scene}.tscn", "--size", str(width), str(height)]
        if mode == 3:
            args.append("--3d")
        run(args, ROOT, timeout=720)
        data = output.read_bytes()
        if sentinel in data:
            raise ValueError("included unrelated file")
        run(args, ROOT)
        if output.read_bytes() != data:
            raise ValueError("non-repeatable build")
        outputs.append(output)
    failures(builder, source, outputs[0])
    protect_files(builder, source, work)
    settings(builder, source, outputs[0], godot)
    return outputs


def themed_project(builder, godot, work, device, adapter, index):
    # The scene never names the project theme or its external style box.
    source = work / "theme"
    source.mkdir()
    write_project_themes(source)
    config = source / "project.godot"
    config.write_text(config.read_text(encoding="utf8").replace(
        "[application]", '[application]\nrun/main_scene="uid://demo"'), encoding="utf8")
    with config.open("a", encoding="utf8") as stream:
        stream.write("\n[gui]\ntheme/custom.windows=null\n")
    exe = work / "theme.exe"
    invalid = subprocess.run([builder, "build", source, exe], cwd=ROOT, capture_output=True, timeout=30)
    if invalid.returncode != 2 or b"--scene" not in invalid.stderr or exe.exists():
        raise ValueError(f"expected a request for a scene path: {invalid}")
    run([builder, "build", source, exe, "--scene", "res://automatic.tscn", "--size", "60", "44"], ROOT)
    moved = source.rename(work / "theme moved")
    page = exe.with_suffix(".html")
    run([exe, "--snapshot", page, *device], work, timeout=720)
    actual = unpack(payload(str(page), page.read_bytes()))
    expected, _ = reference(godot, moved, index, [("automatic", 60, 44, 2)])
    pixels = expected[0].pixels
    if actual.adapter != adapter or not any(pixels[i:i + 4] == b"\xff\0\0\xff" for i in range(0, len(pixels), 4)):
        raise ValueError("missing project theme or wrong adapter")
    compare(actual, expected[0])


def step_scene(source):
    frames = []
    with (source / "step.tscn").open("w", encoding="utf8") as stream:
        print("[gd_scene format=3]", file=stream)
        for i in range(PERIOD):
            color = f"{i / (PERIOD - 1)}, 0.5, 1, 1"
            print(f"""
[sub_resource type="Gradient" id="g{i}"]
colors = PackedColorArray({color}, {color})

[sub_resource type="GradientTexture2D" id="t{i}"]
gradient = SubResource("g{i}")
width = 8
height = 8""", file=stream)
            frames.append(f'{{"duration": 1.0, "texture": SubResource("t{i}")}}')
        print(f"""
[sub_resource type="SpriteFrames" id="cycle"]
animations = [{{"name": &"meter", "speed": 60.0, "loop": true, "frames": [{",".join(frames)}]}}]

[node name="Swatch" type="ColorRect"]
offset_right = 32.0
offset_bottom = 32.0
color = Color(0, 0, 0.25, 1)

[node name="Probe" type="AnimatedSprite2D" parent="."]
position = Vector2(16, 16)
texture_filter = 1
sprite_frames = SubResource("cycle")
animation = &"meter"
autoplay = "meter"
""", file=stream)


def players(builder, source, work):
    # Three autoplay clips and a stationary sprite share one frame library.
    with (source / "playback.tscn").open("a", encoding="utf8") as stream:
        for name, y, speed in [("bounce", 10, -0.75), ("once", 24, 1.0)]:
            stream.write(f"""
[node name="{name}" type="AnimatedSprite2D" parent="."]
position = Vector2(34, {y})
texture_filter = 1
sprite_frames = SubResource("Frames")
animation = &"{name}"
autoplay = "{name}"
speed_scale = {speed}
""")
    step_scene(source)
    scenes = [
        ("step", 32, 32, range(1, PERIOD + 2)),
        ("beacon", 240, 144, [0, 29, 30, 31, 35, 45, 46, 77, 166]),
        ("playback", 48, 32, [0, 1, 7, 8, 15, 16, 23, 32, 52, 53, 83, 3600]),
    ]
    for name, width, height, _ in scenes:
        run([builder, "build", source, work / f"{name}.exe", "--scene", f"res://{name}.tscn",
             "--size", str(width), str(height)], ROOT)
    return scenes


def playback(scenes, godot, moved, work, device, index):
    cases = [(name, w, h, 2) for name, w, h, frames in scenes for _ in frames]
    ticks = [n for _, _, _, frames in scenes for n in frames]
    expected, _ = reference(godot, moved, index, cases, ticks=ticks)
    for case, frame, wanted in zip(cases, ticks, expected, strict=True):
        exe = work / f"{case[0]}.exe"
        page = exe.with_suffix(".html")
        run([exe, "--snapshot", page, "--frame", str(frame), *device], work, timeout=720)
        try:
            compare(unpack(payload(str(page), page.read_bytes())), wanted)
        except ValueError as err:
            raise ValueError(f"frame {frame}: {err}") from err
    compare(expected[0], expected[PERIOD])
    native(work / "step.exe", expected[0], device, expected[:PERIOD])
    print(f"{len(ticks)} sprite snapshots matched Godot, native autoplay, pause, step and resume passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--device", type=int, default=0)
    args = parser.parse_args()
    device = ["--device", str(args.device)] if args.device else []
    godot = args.godot.resolve()
    with tempfile.TemporaryDirectory(prefix="Honk player ") as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise ValueError(f"expected Godot {VERSION}")
        source = work / "project Ａ"
        source.mkdir()
        project(godot, source)
        outputs = package(args.exe.resolve(), source, work, godot)
        scenes = players(args.exe.resolve(), source, work)
        moved = source.rename(work / "relocated")
        invalid_player(outputs[0], work)
        snapshots = []
        for exe in outputs:
            html = exe.with_suffix(".html")
            run([exe, "--snapshot", html, *device], work, timeout=720)
            snapshots.append(unpack(payload(str(html), html.read_bytes())))
        expected, supported = reference(godot, moved, 0, CASES)
        adapter = snapshots[0].adapter
        devices = [int(i) for i, name in supported if name.endswith(" " + adapter)]
        if not adapter or len(devices) != 1:
            raise ValueError(f"ambiguous or missing adapter {adapter!r}")
        if devices[0] != 0:
            expected, _ = reference(godot, moved, devices[0], CASES)
        for actual, wanted in zip(snapshots, expected, strict=True):
            compare(actual, wanted)
        native(outputs[0], snapshots[0], device)
        themed_project(args.exe.resolve(), godot, work, device, adapter, devices[0])
        playback(scenes, godot, moved, work, device, devices[0])
        print(f"{adapter}: {len(outputs) + 1 + len(scenes)} standalone builds matched Godot and native player painted")


if __name__ == "__main__":
    main()
