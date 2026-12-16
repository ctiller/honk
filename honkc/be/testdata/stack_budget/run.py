#!/usr/bin/env python3
"""Check that a program's or worker's native-stack budget (language §10.4,
§11.3) holds exactly while it runs, on each backend and level, with an
already built compiler."""
import argparse
import os
from pathlib import Path
import subprocess

EXPECTED = {
    "after_return": "3\n100\n",
    "after_return_deep": "3\n300\n",
    "nested": "103\n-1\n5000\n",
    "worker": "3\n100\n100\n",
    "reentered": "3\n4\n300 3 301\n300 3 301\n-1 300 -1 -1\n3000\n",
    "unwound": "-1\n300\n-1 3 300\n-1 3 300\n",
    "caught_inside": "-71\n300\n",
    "worker_caught": "-1 300 -1\n-1\n300\n",
    "worker_contained": "false\n300\nfalse\n300\n",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    if {p.stem for p in here.glob("*.honk")} != set(EXPECTED):
        parser.error("the cases differ from EXPECTED")
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    failed = 0
    for name, expected in EXPECTED.items():
        for backend in ("x64", "ir"):
            for level in ("-O0", "-O1", "-O2"):
                result = subprocess.run(
                    [str(compiler), "run", level, "--backend", backend, "--stdlib", str(root / "stdlib"),
                     str(here / f"{name}.honk")],
                    cwd=root, env=env, capture_output=True, text=True, timeout=120)
                passed = result.returncode == 0 and result.stdout == expected
                print(f"{'PASS' if passed else 'FAIL'} {name} {backend} {level}", flush=True)
                if not passed:
                    failed += 1
                    print(f"  status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:300]!r}")
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
