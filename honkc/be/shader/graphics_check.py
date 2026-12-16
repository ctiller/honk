"""Exercise the Honk Vulkan runtime through native Windows honkc.

Requires two Vulkan devices and VK_LAYER_KHRONOS_validation. Missing devices,
validation diagnostics and failed checks are failures, never skipped passes.
Python only launches Honk tests; allocation, submission and readback are Honk.
"""
import argparse
from pathlib import Path
import subprocess
import re

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--case", action="append", help="run only the named test (repeatable)")
    parser.add_argument("--opt", type=int, choices=(0, 1, 2), action="append")
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    expected = {
        "capability": "Graphics: injected capability, transactional output and input rejection passed\n",
        "draw_options": "Graphics: clip intersection and draw defaults passed\n",
        "geometry_cases": "Graphics: vertex layouts, draw ranges and pre-dispatch rejection passed\n",
        "index_ranges": "",
        "indexed_geometry": "",
        "indexed_failure": "".join(
            f"Vulkan: all {count} native allocation failure points cleaned up\n"
            for count in (36, 38)
        ),
        "blend_changes": "".join(
            f"Vulkan: all {count} native allocation failure points cleaned up\n"
            for count in (40, 41)
        ),
        "indexed_render": "".join(
            f"Vulkan device {device}: indexed GUI mesh, signed bases and empty draws passed\n"
            for device in (0, 1)
        ),
        "indexed_features": "Vulkan: index feature requirements and unsupported-device cleanup passed\n",
        "render": "".join(
            f"Vulkan device {device}: {size} matches Honk CPU execution\n"
            for device in (0, 1) for size in ("8x8", "16x4")
        ),
        "allocation_failure": None,
        "push_constants": None,
        "read_storage": None,
        "session_reuse": "",
        "vertex_failure": None,
        "driver_failure": "".join(
            f"Vulkan device {device}: all {count} driver failure points cleaned up\n"
            for device in (0, 1) for count in (18, 22, 26, 25, 28, 39)
        ),
        "vertex_stream": "".join(
            f"Vulkan device {device}: packed vertex stream and draw range passed\n"
            for device in (0, 1)
        ),
        "vertex_formats": "".join(
            f"Vulkan device {device}: all 13 vertex formats and component defaults passed\n"
            for device in (0, 1)
        ),
        "compositing": "".join(
            f"Vulkan device {device}: clipping and alpha compositing passed\n"
            for device in (0, 1)
        ),
        "blend_bounds": "".join(
            f"Vulkan device {device}: source and blend-factor clamping passed\n"
            for device in (0, 1)
        ),
    }
    if args.case and not set(args.case) <= expected.keys():
        parser.error("unknown test, choose from " + ", ".join(expected))
    for opt in args.opt or (0, 1, 2):
        for name, output in expected.items():
            if args.case and name not in args.case:
                continue
            result = subprocess.run(
                [str(compiler), "run", f"-O{opt}", str(HERE / "testdata" / "graphics" / f"{name}.honk")],
                # The driver sweep compiles three shader entries and recreates
                # the Vulkan session at every failure point on both devices.
                cwd=ROOT, capture_output=True, text=True, timeout=600 if name == "driver_failure" else 180,
            )
            matches = result.stdout == output if output is not None else re.fullmatch(
                r"Vulkan: all [1-9][0-9]* native allocation failure points cleaned up\n", result.stdout)
            if result.returncode or not matches or result.stderr:
                raise AssertionError(f"{name} -O{opt}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
            print(f"PASS {name} -O{opt}", flush=True)


if __name__ == "__main__":
    main()
