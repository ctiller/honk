#!/usr/bin/env python3
"""Check that a fixed-mode ADT destination takes a variable-mode value (§4.1),
on each backend, with an already built compiler."""
import argparse
import os
from pathlib import Path
import subprocess

EXPECTED = {
    "moved": "3 10 3 -1\n",
}
BACKENDS = ("c", "x64", "ir")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}

    def run(file, *mode):
        return subprocess.run(
            [str(args.honkc.resolve()), "run", *mode, "--stdlib", str(root / "stdlib"), str(file)],
            cwd=root, env=env, capture_output=True, text=True, timeout=120)

    failed = 0

    def report(passed, name, result):
        nonlocal failed
        failed += not passed
        print(f"{'PASS' if passed else 'FAIL'} {name}", flush=True)
        if not passed:
            print(f"  status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:600]!r}")

    for name, expected in EXPECTED.items():
        for mode in [[level, "--backend", backend] for backend in BACKENDS for level in ("-O0", "-O1", "-O2")]:
            result = run(here / f"{name}.honk", *mode)
            report(result.returncode == 0 and result.stdout == expected, f"{name} {' '.join(mode)}", result)
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
