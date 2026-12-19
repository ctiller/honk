"""Replay inspector preview histories against fresh Godot mobile scenes."""
import argparse
from contextlib import contextmanager
import http.client
from pathlib import Path
import queue
import shutil
import struct
import subprocess
import tempfile
import threading

if __package__:
    from .inspect_fingerprint import HERE, VERSION, compare, payload, reference, run, unpack
else:
    from inspect_fingerprint import HERE, VERSION, compare, payload, reference, run, unpack


HARBOR = ("harbor", 240, 144, 2)
STAGE = ("primitive/stage", 96, 64, 3)
CANVAS = [
    ("Lighthouse", "hide"),
    ("Sailboat", "position", 58, 96),
    ("Sailboat", "z", -3),
    ("Lighthouse", "show"),
    ("Sailboat", "z", 4096),
    ("Lighthouse/Lantern/Glass", "hide"),
    ("Sky/Sun", "position", 25.25, 24.5),
    ("Bay", "hide"),
]
MESH = [
    ("Left", "hide"),
    ("Center", "position3d", -1.25, 0, 0.5),
    ("Survey", "camera"),
    ("Survey", "position3d", 1, 1, 6.75),
    ("Left", "show"),
    ("Camera", "camera"),
]
OPS = ("", "show", "hide", "position", "position3d", "z", "camera")


def record(index, op, x=0, y=0, z=0):
    return struct.pack("<IIfff", index, op, x, y, z)


def indices(nodes):
    # Resolve the oracle's node paths in the snapshot's depth-first order.
    stack = []
    result = {}
    for index, (name, _, children, _, _) in enumerate(nodes):
        while stack and stack[-1][1] == 0:
            stack.pop()
        if stack:
            stack[-1][1] -= 1
        path = "/".join([item[0] for item in stack] + [name])
        result[path.partition("/")[2] or "."] = index
        stack.append([name, children])
    return result


@contextmanager
def inspector(exe, work, case, device, output):
    scene, w, h, mode = case
    flags = ["--3d"] if mode == 3 else []
    with subprocess.Popen([exe, work, f"res://{scene}.tscn", output, str(w), str(h), str(device), *flags, "--live"],
                          cwd=work, stdout=subprocess.PIPE) as proc:
        ready = queue.Queue()

        def reader():
            for line in proc.stdout:
                if line.startswith(b"Live http://127.0.0.1:"):
                    ready.put(line.decode().strip().removeprefix("Live http://"))
            ready.put(None)

        thread = threading.Thread(target=reader, daemon=True)
        thread.start()
        try:
            address = ready.get(timeout=720)
            if not address:
                raise RuntimeError("live inspector failed to start")
            host, _, route = address.partition("/")

            def request(body=None, expected=200, *, origin=None):
                connection = http.client.HTTPConnection(host, timeout=720)
                try:
                    headers = {"Content-Type": "application/octet-stream", "Origin": origin or f"http://{host}"}
                    connection.request("GET" if body is None else "POST", "/" + route, body, headers)
                    response = connection.getresponse()
                    data = response.read()
                    if response.status != expected:
                        raise ValueError(f"{scene}: expected {expected}, received {response.status}")
                    return data
                finally:
                    connection.close()

            yield request
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=15)
            thread.join(timeout=5)


def replay(exe, work, device, case, edits, references, supported, capture):
    output = work / "base.html"
    with inspector(exe, work, case, device, output) as request:
        start = output.read_bytes()
        if request() != start + b"<meta id=live>\n":
            raise ValueError("live page does not wrap the initial snapshot")
        original = unpack(payload(case[0], start))
        name = original.adapter
        if name not in references:
            matches = [int(i) for i, desc in supported if desc.endswith(" " + name)]
            if len(matches) != 1:
                raise ValueError(f"ambiguous or missing adapter {name}")
            references[name], _ = capture(matches[0])
        expected = references[name]
        compare(original, expected[0])
        ids = indices(original.nodes)
        history = [b""]
        for path, op, *values in edits:
            history.append(history[-1] + record(ids[path], OPS.index(op), *values))
        if expected[-1].pixels == original.pixels:
            raise ValueError("edits had no visible effect")
        for i in [*range(1, len(history)), 1, 0, len(history)-1]:
            actual = unpack(payload(case[0], request(history[i])))
            compare(actual, expected[i])
        request(history[1], 400, origin="http://example.invalid")
        for bad in (b"short", record(9999, 1), record(0, 99), record(0, 5, 0.5),
                    record(0, 5, 4097), record(0, 6), record(0, 3, float("nan")),
                    record(0, 4 if case == HARBOR else 3)):
            request(history[1] + bad, 422)
        if request(b"") != start or output.read_bytes() != start:
            raise ValueError("original page changed after edits")
        print(f"{name}: {case[0]} matched {len(history)} states, undo, reset and replay", flush=True)
        return name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--device", type=int, action="append")
    parser.add_argument("--mode", choices=("2d", "3d"))
    args = parser.parse_args()
    godot = args.godot.resolve()
    with tempfile.TemporaryDirectory(prefix="live preview ") as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        (work / "project.godot").write_text("config_version=5\n")
        shutil.copy(HERE / "fixtures/harbor.tscn", work)
        shutil.copytree(HERE / "fixtures/primitive", work / "primitive")
        with (work / "primitive/stage.tscn").open("a") as file:
            file.write('\n[node name="Survey" type="Camera3D" parent="."]\nposition = Vector3(0, 0, 7)\n')
        for case, edits in ((HARBOR, CANVAS), (STAGE, MESH)):
            if args.mode and args.mode != f"{case[-1]}d":
                continue
            histories = [edits[:i] for i in range(len(edits) + 1)]

            def capture(device):
                return reference(godot, work, device, [case] * len(histories), histories)

            first, supported = capture(0)
            references = {first[0].adapter: first}
            seen = set()
            for device in dict.fromkeys(args.device or [0, 1]):
                name = replay(args.exe.resolve(), work, device, case, edits, references, supported, capture)
                if name in seen:
                    raise ValueError(f"duplicate adapter {name}")
                seen.add(name)


if __name__ == "__main__":
    main()
