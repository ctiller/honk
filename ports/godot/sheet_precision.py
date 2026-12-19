"""Measure loop-boundary pixel differences separately from the exact canvas gate."""
import argparse
from pathlib import Path
import struct
import tempfile

if __package__:
    from . import canvas_mesh_cases as mesh, fingerprint as canvas
else:
    import canvas_mesh_cases as mesh
    import fingerprint as canvas


def grids(work):
    commands, frames = {}, []
    camera = canvas.camera_writer(commands, frames)
    scene = (work / "batch-loop.tscn").read_text(encoding="utf8")
    for columns in range(1, 13):
        for rows in range(1, 11):
            name = f"grid-{columns}x{rows}"
            text = scene.replace("size=Vector2(16,8)", f"size=Vector2({4 * columns},{4 * rows})")
            text = text.replace("h_frames = 4", f"h_frames = {columns}")
            text = text.replace("v_frames = 2", f"v_frames = {rows}")
            (work / f"{name}.tscn").write_text(text, encoding="utf8")
            camera(f"multimesh {name}", mesh.TRACE, [], name)
    (work / "cases.bin").write_bytes(struct.pack("<I", len(commands)) + b"".join(commands.values()))
    return commands, frames


def measure(frames, reference, rendered):
    if len(rendered) != len(reference) or len(rendered) != canvas.RECORD * len(frames):
        raise AssertionError("incomplete sheet readback")
    differing = []
    for i, frame in enumerate(frames):
        start = i * canvas.RECORD
        if reference[start:start + 32] != rendered[start:start + 32]:
            raise AssertionError(f"world points differ in {frame}")
        a = reference[start + 32:start + canvas.RECORD]
        b = rendered[start + 32:start + canvas.RECORD]
        if sum(bool(x) for x in a[3::4]) != 192 or a[3::4] != b[3::4]:
            raise AssertionError(f"unexpected instance coverage in {frame}")
        if a != b:
            pixels = sum(a[j:j + 4] != b[j:j + 4] for j in range(0, len(a), 4))
            differing.append(f"{frame.split()[-1]} ({pixels} pixels)")
    return differing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--opt", type=int, choices=range(3), default=1)
    args = parser.parse_args()
    godot = args.godot.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if canvas.run([godot, "--version"], work).decode().strip() != canvas.VERSION:
            raise RuntimeError(f"expected Godot {canvas.VERSION}")
        canvas.project(godot, work)
        commands, frames = grids(work)
        exe = work / "sheet.exe"
        canvas.run([args.honkc.resolve(), "build", "--trust=unverified", f"-O{args.opt}", "--no-debug",
                    canvas.HERE / "fingerprint.honk", "-o", exe], canvas.ROOT, timeout=720)
        refs = {}
        for device in (0, 1):
            name, _, pixels, _, trace = canvas.capture(godot, work, device)
            refs[name] = pixels, canvas.camera_records(frames, trace, commands)
        for device in (0, 1):
            (work / "device.bin").write_bytes(struct.pack("<I", device))
            for output in ("adapter.txt", "honk.bin", "camera.bin"):
                (work / output).unlink(missing_ok=True)
            canvas.run([exe], work, timeout=720)
            name = (work / "adapter.txt").read_text(encoding="utf8")
            pixels, traces = refs.pop(name)
            actual = canvas.camera_records(frames, (work / "camera.bin").read_bytes(), commands)
            if traces != actual:
                raise AssertionError(f"instance or camera records differ on {name}")
            differences = measure(frames, pixels, (work / "honk.bin").read_bytes())
            print(f"{name} -O{args.opt} differing grids {len(differences)}/{len(frames)}", *differences)


if __name__ == "__main__":
    main()
