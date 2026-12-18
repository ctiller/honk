#!/usr/bin/env python3
"""Check that a program's or worker's native-stack budget (language §10.4,
§11.3) holds exactly while it runs, on each backend and level, with an
already built compiler."""
import argparse
import os
from pathlib import Path
import resource
import subprocess

EXPECTED = {
    "after_return": "3\n100\n",
    "after_return_deep": "3\n300\n",
    "nested": "103\n-1\n5000\n",
    "defer_unwound": "second 12 12\nfirst 16\n8\nbelow 8\nbelow 8\nsecond 12 12\nfirst 16\n-1\n"
                     "nested 8 -1 16\n-1\nbelow 8\nbelow 8\nsecond 12 12\nfirst 16\n-1\n"
                     "below 8\ninnermost 4500\ninner -1\nwide 5000 8 -1 4000\n-1\n3000\n",
    "defer_over": "",
    "huge": "defer 3000\n-1\n",
    "unwound_main": "defer 3000\n-1\ndefer 3000\n-1\n",
    "handled": "8 -1 299\n0 -1\n",
    "worker": "3\n100\n100\n",
    "reentered": "3\n4\n300 3 301\n300 3 301\n-1 300 -1 -1\n3000\n",
    "unwound": "-1\n300\n-1 3 300\n-1 3 300\n",
    "caught_inside": "-71\n300\n",
    "worker_caught": "-1 300 -1\n-1\n300\n",
    "worker_contained": "false\n300\nfalse\n300\n",
}

# The case that ends as an unhandled abort does, and what it reports.
FAILS = {"defer_over": "unwind out of defer during unwind"}

# Runs more: what `main`'s own stack leaves free differs from one to the next.
UNLIMITED = "unwound_main"
RUNS = 10


def unlimited_stack():
    hard = resource.getrlimit(resource.RLIMIT_STACK)[1]
    resource.setrlimit(resource.RLIMIT_STACK, (hard, hard))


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
    runs = [(name, backend, level, None, "") for name in EXPECTED for backend in ("x64", "ir")
            for level in ("-O0", "-O1", "-O2")]
    runs += [(UNLIMITED, "x64", "-O1", unlimited_stack, f" with an unlimited stack, run {i}") for i in range(RUNS)]
    for name, backend, level, setup, how in runs:
        result = subprocess.run(
            [str(compiler), "run", level, "--backend", backend, "--stdlib", str(root / "stdlib"),
             str(here / f"{name}.honk")],
            cwd=root, env=env, capture_output=True, text=True, timeout=120, preexec_fn=setup)
        passed = (result.returncode == (70 if name in FAILS else 0) and result.stdout == EXPECTED[name]
                  and FAILS.get(name, "") in result.stderr)
        print(f"{'PASS' if passed else 'FAIL'} {name} {backend} {level}{how}", flush=True)
        if not passed:
            failed += 1
            print(f"  status {result.returncode}; stdout {result.stdout!r}; {result.stderr[:300]!r}")
    print(f"{failed} failures")
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
