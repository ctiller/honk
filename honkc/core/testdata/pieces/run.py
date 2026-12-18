#!/usr/bin/env python3
"""Check that a program importing honkc's own files in pieces compiles, with
an already built compiler: each imports what its declarations name."""
import argparse
import os
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    failed = 0
    for case in sorted(here.glob("*.honk")):
        result = subprocess.run(
            [str(args.honkc.resolve()), "check", "--stdlib", str(root / "stdlib"), str(case)],
            cwd=root, env=env, capture_output=True, text=True, timeout=120)
        print(f"{'FAIL' if result.returncode else 'PASS'} {case.stem}", flush=True)
        if result.returncode:
            failed += 1
            print(result.stderr[:600])
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
