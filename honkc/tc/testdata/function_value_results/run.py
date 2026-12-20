#!/usr/bin/env python3
"""A call of a function value is a call: its value is a temporary even where
the function's body value names a variable (language §4.1, §9.2).

Each case's first line is its output, lines parted by `|`, or `reject:` and
what its error holds. Runs an already built compiler on three backends, at
-O0, -O1 and -O2."""
import argparse
import os
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    parser.add_argument("--backend", action="append", choices=["x64", "c", "ir"])
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    failed = count = 0
    for case in sorted(here.glob("*.honk")):
        want = case.read_text().splitlines()[0].removeprefix("//! ")
        for backend, level in [(b, o) for b in args.backend or ["x64", "c", "ir"] for o in ["-O0", "-O1", "-O2"]]:
            result = subprocess.run(
                [str(args.honkc.resolve()), "run", level, "--backend", backend, "--stdlib", str(root / "stdlib"), str(case)],
                cwd=root, env=env, capture_output=True, text=True, timeout=120)
            if want.startswith("reject: "):
                passed = result.returncode != 0 and not result.stdout and any(
                    "error:" in l and want[8:] in l for l in result.stderr.splitlines())
            else:
                passed = result.returncode == 0 and result.stdout == want.replace("|", "\n") + "\n"
            count += 1
            if not passed:
                failed += 1
                print(f"FAIL {case.stem} {backend} {level}: status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:300]!r}")
    print(f"{count} runs, {failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
