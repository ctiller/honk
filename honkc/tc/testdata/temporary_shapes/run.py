#!/usr/bin/env python3
"""Check that a const reference parameter takes a temporary, a generic one in
its own type and an ADT one from a narrower shape (§7.1, §8.2, §9.2), on each backend and level, with an already built
compiler."""
import argparse
import os
from pathlib import Path
import subprocess

RUN = {
    "arguments": "5 12\n5 12\n4 9\n4 6 36 49\n",
    "generic": "1 2 7 true\n3 4\n5\n",
}
REJECT = {
    "reject_mutable": "no matching overload",
    "reject_other": "no matching overload",
    "reject_tie": "ambiguous call to f",
}
MODES = [[level, "--backend", backend] for backend in ("c", "x64", "ir") for level in ("-O0", "-O1", "-O2")]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    if {p.stem for p in here.glob("*.honk")} != set(RUN) | set(REJECT):
        parser.error("the cases differ from RUN and REJECT")
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    failed = 0
    for name, mode in [(n, m) for n in RUN for m in MODES] + [(n, MODES[0]) for n in REJECT]:
        result = subprocess.run(
            [str(args.honkc.resolve()), "run", *mode, "--stdlib", str(root / "stdlib"), str(here / f"{name}.honk")],
            cwd=root, env=env, capture_output=True, text=True, timeout=120)
        if name in RUN:
            passed = result.returncode == 0 and result.stdout == RUN[name]
        else:
            passed = result.returncode != 0 and not result.stdout and REJECT[name] in result.stderr
        print(f"{'PASS' if passed else 'FAIL'} {name} {' '.join(mode)}", flush=True)
        if not passed:
            failed += 1
            print(f"  status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:600]!r}")
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
