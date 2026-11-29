#!/usr/bin/env python3
"""Which overflow and conversion checks honkc closes, and that the program
still runs as before.

Each case marks a line `// closed` (every overflow or `as` check on the line
is closed by bce or the proof pass) or `// kept` (at least one stays), read
from `HONKC_CHECKS=1 honkc check`'s report. The case then runs with
`honkc run` (and `--backend x64` with --x64): its exit status is the
`// exit: N` line's (0 if none) and its output the `// out: ` lines'.

  python3 honkc/bce/testdata/overflow/run.py --honkc build/honkc [--x64] [case.honk ...]
"""
import argparse
import os
from pathlib import Path
import re
import subprocess

KINDS = {"add", "sub", "mul", "neg", "incdec", "opassign", "cast", "fcast"}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--honkc", type=Path, required=True)
    ap.add_argument("--x64", action="store_true")
    ap.add_argument("--timeout", type=float, default=120)
    ap.add_argument("cases", nargs="*")
    args = ap.parse_args()
    here = Path(__file__).resolve().parent
    repo = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONKC_")}
    env.setdefault("HONK_STDLIB", str(repo / "stdlib"))
    cases = [Path(c).resolve() for c in args.cases] or sorted(here.glob("*.honk"))
    bad = 0
    for case in cases:
        text = case.read_text().split("\n")
        r = subprocess.run([str(args.honkc.resolve()), "check", str(case)], cwd=repo,
                           env=dict(env, HONKC_CHECKS="1"), capture_output=True,
                           text=True, timeout=args.timeout)
        errs = []
        if r.returncode != 0:
            errs.append(f"check exit {r.returncode}: {r.stderr[-2000:]}")
        lines = {}
        for l in r.stderr.split("\n"):
            p = l.split("\t")[0].split()
            if len(p) >= 4 and p[0] == "CHK" and p[1] in KINDS and p[3].startswith(str(case) + ":"):
                ln = int(p[3].rsplit(":", 2)[1])
                lines.setdefault(ln, []).append(p[2] == "1")
        for i, src in enumerate(text, 1):
            m = re.search(r"// (closed|kept)\s*$", src)
            if not m:
                continue
            got = lines.get(i)
            if not got:
                errs.append(f"line {i}: no check reported: {src.strip()}")
            elif m.group(1) == "closed" and not all(got):
                errs.append(f"line {i}: kept, expected closed: {src.strip()}")
            elif m.group(1) == "kept" and all(got):
                errs.append(f"line {i}: closed, expected kept: {src.strip()}")
        want_exit = 0
        want_out = []
        for src in text:
            if src.startswith("// exit: "):
                want_exit = int(src[len("// exit: "):])
            if src.startswith("// out: "):
                want_out.append(src[len("// out: "):])
        for backend in (["ir", "x64"] if args.x64 else ["c"]):
            cmd = [str(args.honkc.resolve()), "run"] + ([] if backend == "c" else ["--backend", backend]) + [str(case)]
            r = subprocess.run(cmd, cwd=repo, env=env, capture_output=True, text=True,
                               timeout=args.timeout)
            if r.returncode != want_exit:
                errs.append(f"{backend} run exit {r.returncode}, expected {want_exit}: {r.stderr[-1000:]}")
            elif want_out and r.stdout.rstrip("\n").split("\n") != want_out:
                errs.append(f"{backend} run output {r.stdout!r}, expected {want_out!r}")
        print(f"{'FAIL' if errs else 'PASS'} {case.name}", flush=True)
        for e in errs:
            print("    " + e)
        bad += bool(errs)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
