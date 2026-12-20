#!/usr/bin/env python3
"""Check that a call to an overloaded name performs the row of the overload it
resolves to (effects §3.1) and no other, with an already built compiler."""
import argparse
import os
from pathlib import Path
import subprocess

RUN = {
    "argument_types": "3 3 6 3 4 6\n101 200 307\n",
    "two_programs": "3\n4 5 6\n3\n7\n",
    "program_in_handler": "34\n45\n",
    "joined_handles": "1 2 3 4 9\n7\n5 15\n",
}
REJECT = {
    "reject_overload": "Thread",
    "reject_program": "Thread",
    "reject_handler": "Ask",
    "reject_joined": "Ask",
}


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
    for name in [*RUN, *REJECT]:
        result = subprocess.run(
            [str(args.honkc.resolve()), "run", "--backend", "x64", "--stdlib", str(root / "stdlib"), str(here / f"{name}.honk")],
            cwd=root, env=env, capture_output=True, text=True, timeout=120)
        if name in RUN:
            passed = result.returncode == 0 and result.stdout == RUN[name]
        else:
            passed = result.returncode != 0 and not result.stdout and any(
                "error:" in l and REJECT[name] in l for l in result.stderr.splitlines())
        print(f"{'PASS' if passed else 'FAIL'} {name}", flush=True)
        if not passed:
            failed += 1
            print(f"  status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:600]!r}")
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
