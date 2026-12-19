"""Render identical ArrayMesh streams and packed primitive scenes on both stacks."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import struct
import tempfile

if __package__:
    from .array_cases import add_arrays, compare_arrays, surface, validate_arrays
    from .budget_cases import add_budgets, validate_budgets
    from .billboard_cases import add_billboards, validate_billboards
    from .detail_cases import add_detail, compare_detail, validate_detail
    from .diffuse_cases import add_diffuse, compare_diffuse, validate_diffuse
    from .clearcoat_cases import add_clearcoat, compare_clearcoat, validate_clearcoat
    from .distance_cases import add_distances, validate_distances
    from .emission_cases import add_emission, validate_emission
    from .environment_cases import add_environment, compare_environment, validate_environment
    from .fog_cases import add_fog, validate_fog
    from .sun_cases import add_sun, validate_sun
    from .visibility_cases import add_visibility, validate_visibility
    from .albedo_cases import add_albedo, write_images
    from .directional_cases import add_directional, validate_directional
    from .layer_cases import add_layers, validate_layers
    from .local_light_cases import add_local_lights, validate_local_lights
    from .map_cases import add_maps, validate_maps
    from .normal_cases import add_normals, compare_normal, validate_normals
    from .material_cases import add_materials, material_limits, validate_materials
    from .fingerprint import HERE, ROOT, VERSION, run
    from .primitive_cases import add_primitives, compare_geometry, validate_primitives
    from .saved_cases import add_saved, validate_saved
else:
    from array_cases import add_arrays, compare_arrays, surface, validate_arrays
    from budget_cases import add_budgets, validate_budgets
    from billboard_cases import add_billboards, validate_billboards
    from detail_cases import add_detail, compare_detail, validate_detail
    from diffuse_cases import add_diffuse, compare_diffuse, validate_diffuse
    from clearcoat_cases import add_clearcoat, compare_clearcoat, validate_clearcoat
    from distance_cases import add_distances, validate_distances
    from emission_cases import add_emission, validate_emission
    from environment_cases import add_environment, compare_environment, validate_environment
    from fog_cases import add_fog, validate_fog
    from sun_cases import add_sun, validate_sun
    from visibility_cases import add_visibility, validate_visibility
    from albedo_cases import add_albedo, write_images
    from directional_cases import add_directional, validate_directional
    from layer_cases import add_layers, validate_layers
    from local_light_cases import add_local_lights, validate_local_lights
    from map_cases import add_maps, validate_maps
    from normal_cases import add_normals, compare_normal, validate_normals
    from material_cases import add_materials, material_limits, validate_materials
    from fingerprint import HERE, ROOT, VERSION, run
    from primitive_cases import add_primitives, compare_geometry, validate_primitives
    from saved_cases import add_saved, validate_saved

SIZE = 48 * 32 * 4
RED, GREEN, BLUE = (1, 0, 0), (0, 1, 0), (0, 0, 1)
IDENTITY = (1, 0, 0, 0, 1, 0, 0, 0, 1)


def instance(mesh=0, color=RED, origin=(0, 0, -3), basis=IDENTITY, parent=0, cull=0, hidden=0, flags=0):
    return struct.pack("<5I15f", mesh, parent, cull, hidden, flags, *color, *basis, *origin)


def cases():
    triangle = [(-2, -1, 0), (0, 2, 0), (2, -1, 0)]
    quad = [(-2, -1, 0), (-2, 1, 0), (2, 1, 0), (2, -1, 0)]
    order = [0, 1, 2, 2, 3, 0]
    surfaces = [surface(triangle, [0, 1, 2]), surface(triangle, [2, 1, 0]), surface(quad, order)]
    for sign in (1, -1):
        surfaces.append(surface([(x, y, sign * x * 0.75) for x, y, _ in quad], order))
    surfaces.append(surface([(-1, -1, -2), (0, 0.35, -0.1), (1, -1, -2)], [0, 1, 2]))
    vertices = [(x, y, z) for z in (-1, 1) for y in (-1, 1) for x in (-1, 1)]
    box = []
    for face in [(4, 6, 7, 5), (1, 3, 2, 0), (5, 7, 3, 1),
                 (0, 2, 6, 4), (6, 2, 3, 7), (0, 4, 5, 1)]:
        box.extend(face[i] for i in order)
    surfaces.append(surface(vertices, box))
    corpus = {}

    def add(name, *objects, camera=0):
        corpus[name] = (struct.pack("<III", camera, len(surfaces), len(objects))
                        + b"".join(surfaces) + b"".join(objects))

    add("empty")
    add("front", instance())
    add("back", instance(1))
    add("front culled", instance(cull=1))
    add("back shown", instance(1, cull=1))
    add("two sided", instance(1, cull=2))
    add("reflected", instance(basis=(-1, *IDENTITY[1:])))
    add("mirror front", instance(), camera=4)
    add("mirror back", instance(1), camera=4)
    add("double reflection", instance(basis=(-1, *IDENTITY[1:])), camera=4)
    add("invisible", instance(hidden=1), instance(parent=2))
    add("outside", *(instance(origin=p) for p in [(0, 0, 1), (0, 0, -13), (0, 0, -0.25), (20, 0, -3)]))
    add("near clip", instance(5, GREEN, (0, 0, 0)))
    add("far clip", instance(3, BLUE, (0, 0, -11.75)))
    near, far = instance(0, BLUE, (0, 0, -2)), instance(2, GREEN, (0, 0, -4))
    add("near first", near, far)
    add("far first", far, near)
    add("midtone", instance(color=(0.125, 0.25, 0.5)))
    add("dark", instance(color=(0.01, 0.6, 0.75)))
    for i in range(256):
        add(f"ramp {i}", instance(color=(i / 255, i / 256, (i + 0.5) / 256)))
    for camera in range(5):
        a, b = instance(3), instance(4, GREEN)
        add(f"cross {camera}", a, b, camera=camera)
        add(f"reverse {camera}", b, a, camera=camera)
        add(f"shared {camera}", instance(parent=1), instance(color=BLUE, origin=(-1.25, 0, -4)),
            instance(2, GREEN, (1.75, -1, -3.75)), camera=camera)
        add(f"cube {camera}", instance(6, BLUE, (0.5, -0.25, -3.5),
            (0.8, 0, -0.6, 0, 0.75, 0, 0.6, 0, 0.8)), instance(2, GREEN, (0, 0, -3)), camera=camera)
    add_arrays(corpus, instance)
    return corpus


def reference(godot, work, index, corpus):
    output = work / "godot.bin"
    output.unlink(missing_ok=True)
    trace = work / "godot-geometry.bin"
    trace.unlink(missing_ok=True)
    arrays = work / "godot-arrays.bin"
    arrays.unlink(missing_ok=True)
    log = run([godot, "--verbose", "--gpu-index", str(index), "--rendering-method", "mobile",
               "--rendering-driver", "vulkan", "--audio-driver", "Dummy", "--resolution", "64x64",
               "--disable-vsync", "--path", work, "--script", HERE / "mesh_3d_oracle.gd"], work, offscreen=True).decode()
    names = [line.removeprefix("Adapter=") for line in log.splitlines() if line.startswith("Adapter=")]
    if len(names) != 1 or not names[0] or f"Using Device #{index}:" not in log:
        raise RuntimeError(f"could not identify Godot Vulkan device {index}\n{log}")
    supported = re.findall(r"^\s*#(\d+): (.+) - Supported,", log, re.MULTILINE)
    data = output.read_bytes()
    if len(data) != SIZE * len(corpus):
        raise AssertionError("incomplete Godot readback")
    return names[0], data, supported, trace.read_bytes(), arrays.read_bytes()


def validate(corpus, data):
    frames = {key: data[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus)}
    validate_arrays(frames)
    validate_budgets(frames)
    validate_billboards(frames)
    validate_detail(frames)
    validate_diffuse(frames)
    validate_clearcoat(frames)
    validate_distances(frames)
    validate_emission(frames)
    validate_environment(frames)
    validate_fog(frames)
    validate_sun(frames)
    validate_visibility(frames)
    validate_directional(frames)
    validate_layers(frames)
    validate_local_lights(frames)
    validate_maps(frames)
    validate_normals(frames)
    validate_materials(frames)
    validate_primitives(frames)
    validate_saved(frames)
    blank = {"empty", "back", "mirror back", "front culled", "outside", "invisible",
             "layers-zero-camera", "layers-zero-mesh", "env-no-camera"}
    if {name for name, frame in frames.items() if not any(frame)} != blank:
        raise AssertionError("unexpected coverage or empty Godot frame")
    if any(frames[key] != frames["front"] for key in ("reflected", "back shown", "two sided", "mirror front", "double reflection")):
        raise AssertionError("winding and culling disagree")
    if frames["near first"] != frames["far first"]:
        raise AssertionError("occlusion changed with submission order")
    center = 4 * (16 * 48 + 24)
    if frames["midtone"][center:center + 4] != bytes((31, 64, 127, 255)):
        raise AssertionError("missing mobile 10-bit color conversion")
    if len({frames[f"ramp {i}"][center:center + 4] for i in range(256)}) < 200:
        raise AssertionError("missing albedo variation")
    if len({frames[f"shared {i}"] for i in range(5)}) != 5:
        raise AssertionError("missing camera transition")
    for i in range(5):
        if frames[f"cross {i}"] != frames[f"reverse {i}"]:
            raise AssertionError("intersecting surfaces depend on draw order")
    # Both orthographic surfaces project to the same rectangle.
    cross = frames["cross 1"]
    left = 4 * (16 * 48 + 19)
    right = 4 * (16 * 48 + 28)
    if cross[left:left + 4] != bytes((0, 255, 0, 255)) or cross[right:right + 4] != bytes((255, 0, 0, 255)):
        raise AssertionError("missing per-fragment depth transition")
    grid = frames["albedo-grid"]
    expected = bytes(c for y in range(32) for x in range(48)
                     for c in (255 * (x < 16), 255 * (16 <= x < 32), 255 * (y >= 16), 255))
    if grid != expected or frames["albedo-mip-nearest"] != grid or frames["albedo-clear"] != b"\xff" * SIZE:
        raise AssertionError("incorrect texture orientation, alpha or reset")
    if frames["albedo-repeat"] == frames["albedo-clamp"] or frames["albedo-default"] != frames["albedo-linear"]:
        raise AssertionError("unexpected sampler defaults or UV wrap")
    for key in ("albedo-linear", "albedo-linear-tones"):
        if len(set(struct.iter_unpack("4B", frames[key]))) < 500:
            raise AssertionError(f"{key} lacks filtered colors")
    shared = frames["albedo-shared"]
    strips = [b"".join(shared[j + x:j + x + 48] for j in range(0, SIZE, 192)) for x in range(0, 192, 48)]
    if strips[0] != b"\xff" * (SIZE // 4) or strips[1] != strips[3] or len(set(strips)) != 3:
        raise AssertionError("missing material precedence or shared texture")


def compare(corpus, ref, got, iris):
    if len(ref) != len(got) or len(ref) != len(corpus) * SIZE:
        raise AssertionError(f"expected {len(ref)} bytes, got {len(got)}")
    # Bound normals, positional lighting and materials separately.
    # Alpha, coverage and all other frames stay byte exact.
    names = list(corpus)
    curved = {"lambert-sphere", "lambert-perspective", "lambert-capsule", "lambert-cylinder"}
    lighting = 0
    local = {"local-perspective", "local-near" if iris else "local-sphere"}
    positional = 0
    limits = material_limits(iris)
    materials = 0
    # Only four achromatic map highlights have a one-code allowance.
    # Bound each separately, in pixels, and keep their RGB channels equal.
    map_limits = {"maps-rough-spec-0": 2 if iris else 4, "maps-rough-spec-1": 30 if iris else 18,
                  "maps-packed-spec-0": 16 if iris else 35, "maps-standard-spec-0": 16 if iris else 35}
    map_counts = dict.fromkeys(map_limits, 0)
    comparisons = {"normal": compare_normal, "detail": compare_detail, "diffuse": compare_diffuse,
                   "coat": compare_clearcoat, "env": compare_environment}
    differences = dict.fromkeys(comparisons, 0)
    last_map = -1
    for offset, (a, b) in enumerate(zip(ref, got)):
        if a != b:
            index, byte = divmod(offset, SIZE)
            group, _, label = names[index].partition("-")
            if group in comparisons:
                if index != last_map:
                    last_map = index
                    start = offset - byte
                    differences[group] += comparisons[group](label, ref[start:start + SIZE], got[start:start + SIZE], iris)
                continue
            pixel, channel = divmod(byte, 4)
            if names[index] in map_limits and channel < 3 and abs(a - b) == 1 and 70 < min(a, b) and max(a, b) < 255:
                start = offset - channel
                if (ref[start:start + 4] == bytes((a, a, a, 255)) and got[start:start + 4] == bytes((b, b, b, 255))):
                    if channel == 0:
                        map_counts[names[index]] += 1
                    if map_counts[names[index]] <= map_limits[names[index]]:
                        continue
            if names[index] in curved and channel < 3 and abs(a - b) == 1:
                lighting += 1
                continue
            if names[index] in local and channel < 3 and abs(a - b) == 1:
                positional += 1
                continue
            if (channel < 3 and abs(a - b) <= limits.get(names[index], 0)
                    and not (names[index].startswith("material-mirror-") and 255 in (a, b))
                    and min(a, b) >= 13 and ref[offset - channel + 3] == 255):
                # Outside the curved cases only dark conversion steps
                # may differ by more than one sRGB level.
                curved_material = names[index] in {"material-sphere-metal", "material-sphere-toon", "material-implicit-sphere"}
                delta = abs(a - b)
                if (delta == 1 or (delta <= 3 and curved_material) or (delta == 2 and max(a, b) <= 70)
                        or (delta == 3 and max(a, b) <= 36) or sorted((a, b)) in ([13, 18], [18, 22])):
                    materials += 1
                    continue
            raise AssertionError(f"{names[index]} ({pixel % 48},{pixel // 48}) "
                                 f"{'RGBA'[channel]} Godot={a} Honk={b}")
    if materials > (2889 if iris else 3191):
        raise AssertionError(f"too many material differences: {materials}")
    return (lighting, positional, materials, sum(map_counts.values()),
            differences["normal"], differences["detail"], differences["diffuse"], differences["coat"], differences["env"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--godot", type=Path, required=True)
    parser.add_argument("--opt", type=int, choices=range(3), action="append")
    parser.add_argument("--device", type=int, action="append")
    args = parser.parse_args()
    compiler, godot = args.honkc.resolve(), args.godot.resolve()
    corpus = cases()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if run([godot, "--version"], work).decode().strip() != VERSION:
            raise RuntimeError(f"expected Godot {VERSION}")
        (work / "project.godot").write_text('config_version=5\n[application]\nconfig/name="Mesh"\n')
        write_images(work)
        run([godot, "--headless", "--path", work, "--import", "--audio-driver", "Dummy"], work)
        shutil.copy(HERE / "fixtures/spatial/meshes.tscn", work)
        add_primitives(work, corpus)
        add_albedo(work, corpus)
        add_directional(work, corpus)
        add_local_lights(work, corpus)
        add_materials(work, corpus)
        add_saved(godot, work, corpus)
        add_emission(work, corpus)
        add_maps(work, corpus)
        add_normals(work, corpus)
        add_detail(work, corpus)
        add_diffuse(work, corpus)
        add_clearcoat(work, corpus)
        add_environment(work, corpus)
        add_layers(work, corpus)
        add_budgets(work, corpus)
        add_billboards(work, corpus)
        add_distances(work, corpus)
        add_visibility(work, corpus)
        add_fog(work, corpus)
        add_sun(work, corpus)
        payload = struct.pack("<I", len(corpus)) + b"".join(corpus.values())
        (work / "mesh.bin").write_bytes(bytes(4) + payload)
        name, ref, supported, trace, arrays = reference(godot, work, 0, corpus)
        validate(corpus, ref)
        references = {name: (ref, trace, arrays)}
        for opt in args.opt or range(3):
            exe = work / f"mesh{opt}.exe"
            run([compiler, "build", "--trust=unverified", f"-O{opt}", "--no-debug",
                 HERE / "mesh_3d_fingerprint.honk", "-o", exe], ROOT)
            for device in args.device or (0, 1):
                (work / "mesh.bin").write_bytes(struct.pack("<I", device) + payload)
                for file in ("adapter.txt", "honk.bin", "honk-geometry.bin", "honk-arrays.bin", "vertex.spv", "fragment.spv"):
                    (work / file).unlink(missing_ok=True)
                # Cold pipeline compilation and the full draw stream can
                # take over four minutes when adapters are shared.
                run([exe], work, timeout=720)
                name = (work / "adapter.txt").read_text(encoding="utf-8")
                matches = [int(i) for i, desc in supported if desc.endswith(" " + name)]
                if not name or len(matches) != 1:
                    raise RuntimeError(f"ambiguous or missing Godot device {name!r}")
                if name not in references:
                    actual, ref, _, trace, arrays = reference(godot, work, matches[0], corpus)
                    if actual != name:
                        raise RuntimeError(f"expected {name}, got {actual}")
                    validate(corpus, ref)
                    references[name] = (ref, trace, arrays)
                for stage in ("vertex", "fragment"):
                    run(["spirv-val", "--target-env", "vulkan1.1", work / f"{stage}.spv"], work)
                got = (work / "honk.bin").read_bytes()
                expected, trace, arrays = references[name]
                records = compare_arrays(corpus, arrays, (work / "honk-arrays.bin").read_bytes())
                scenes = compare_geometry(corpus, trace, (work / "honk-geometry.bin").read_bytes())
                iris = "Iris(R) Xe" in name
                lighting, positional, materials, highlights, normals, details, diffuse, coat, env = compare(corpus, expected, got, iris)
                validate_environment({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("env-")})
                validate_fog({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("fog-")})
                validate_sun({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("sun-")})
                validate_clearcoat({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("coat-")})
                validate_diffuse({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("diffuse-")})
                validate_detail({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("detail-")})
                validate_maps({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("maps-")})
                validate_normals({key: got[i * SIZE:(i + 1) * SIZE] for i, key in enumerate(corpus) if key.startswith("normal-")})
                exact = sum(expected[i:i + SIZE] == got[i:i + SIZE] for i in range(0, len(expected), SIZE))
                print(f"PASS -O{opt} {name} {exact} exact frames, "
                      f"RGB deltas of one on curved surfaces {lighting}, local lights {positional}, "
                      f"bounded material differences {materials}, map highlight pixels {highlights}, "
                      f"normal map pixels {normals}, detail pixels {details}, rim and backlight pixels {diffuse}, "
                      f"clearcoat pixels {coat}, environment pixels {env}, "
                      f"Godot {hashlib.sha256(expected).hexdigest()} Honk {hashlib.sha256(got).hexdigest()} "
                      f"{scenes} geometry traces {hashlib.sha256(trace).hexdigest()} "
                      f"{records} surfaces {hashlib.sha256(arrays).hexdigest()}", flush=True)


if __name__ == "__main__":
    main()
