#!/usr/bin/env python3
"""`honkc build -o <out>` whose directory does not exist fails at once.

The build must stop before compiling, with status 1, an error naming the
output and no output written; the same build into a directory that exists
succeeds and its program runs.

  honkc/driver/testdata/build_outdir/run.py --honkc <honkc> --out <dir> [--stdlib <dir>]
"""
import argparse, os, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--stdlib", default=str(HERE.parents[3] / "stdlib"))
    a = ap.parse_args()
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    out = Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    fails = 0

    missing = out / "no-such-dir" / "hello"
    t0 = time.time()
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(missing)],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    err = p.stderr.decode(errors="replace")
    if p.returncode != 1 or "directory does not exist" not in err or missing.exists():
        print(f"FAIL missing directory: status {p.returncode}, stderr {err.strip()[:300]!r}")
        fails += 1
    else:
        print(f"PASS missing directory refused ({time.time() - t0:.1f} s)")

    good = out / "hello"
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(good)],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    r = subprocess.run([str(good)], capture_output=True, timeout=60) if p.returncode == 0 else None
    if r is None or r.returncode != 0 or r.stdout != b"hello\n":
        print(f"FAIL existing directory: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS existing directory builds and runs")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
