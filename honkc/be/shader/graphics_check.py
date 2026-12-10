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
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    expected = {
        "capability": "Graphics: injected capability, transactional output and input rejection passed\n",
        "draw_options": "Graphics: clip intersection and draw defaults passed\n",
        "geometry_cases": "Graphics: vertex layouts, draw ranges and pre-dispatch rejection passed\n",
        "index_ranges": "",
        "render": "".join(
            f"Vulkan device {device}: {size} matches Honk CPU execution\n"
            for device in (0, 1) for size in ("8x8", "16x4")
        ),
        "allocation_failure": None,
        "vertex_failure": None,
        "driver_failure": "".join(
            f"Vulkan device {device}: all {count} driver failure points cleaned up\n"
            for device in (0, 1) for count in (18, 22)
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
    for opt in (0, 1, 2):
        for name, output in expected.items():
            result = subprocess.run(
                [str(compiler), "run", f"-O{opt}", str(HERE / "testdata" / "graphics" / f"{name}.honk")],
                cwd=ROOT, capture_output=True, text=True, timeout=180,
            )
            matches = result.stdout == output if output is not None else re.fullmatch(
                r"Vulkan: all [1-9][0-9]* native allocation failure points cleaned up\n", result.stdout)
            if result.returncode or not matches or result.stderr:
                raise AssertionError(f"{name} -O{opt}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
            print(f"PASS {name} -O{opt}", flush=True)


if __name__ == "__main__":
    main()
