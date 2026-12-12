#!/usr/bin/env python3
"""Signed division, remainder and negated literals compute their language
meaning (language 6.2, 6.3) on every backend (C, x64, ir), at -O0, -O1 and
-O2, all --trust=unverified (nothing runs verified yet, tools 7.1): one
wrong value anywhere fails.

Each case's expected output is its `// out: ` lines. remainder.honk divides
by values bce's terms cannot express (`-k`, a call's value, an element),
which bce once judged non-negative, so the C, x64 and ir code divided them
unsigned (`7 % -3` gave 7 from -O1 on). literals.honk and float32.honk are
the same arithmetic on literals and constants: the least i64 written as a
negated literal, and float constants used as f32, each literal rounding
once from its text.

  python3 honkc/bce/testdata/signed_division/run.py --honkc build/honkc [--cap cap.sh]
"""
import argparse, os, subprocess, sys
from pathlib import Path

BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--honkc", type=Path, required=True)
    ap.add_argument("--cap", default=None)
    a = ap.parse_args()
    here = Path(__file__).resolve().parent
    repo = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    bad = runs = 0
    for case in sorted(here.glob("*.honk")):
        want = "".join(l.split("// out: ", 1)[1] + "\n" for l in case.read_text().splitlines()
                       if "// out: " in l)
        for b, bf in BACKENDS.items():
            for lv in ["-O0", "-O1", "-O2"]:
                for tr in ["unverified"]:
                    cmd = [str(a.honkc.resolve()), "run", *bf, lv, f"--trust={tr}",
                           "--stdlib", str(repo / "stdlib"), str(case)]
                    if a.cap:
                        cmd = [a.cap, "4G", "timeout", "300", *cmd]
                    p = subprocess.run(cmd, cwd=repo, env=env, stdin=subprocess.DEVNULL,
                                       capture_output=True, text=True, timeout=600)
                    runs += 1
                    if p.returncode != 0 or p.stdout != want:
                        bad += 1
                        print(f"FAIL {case.name} {b} {lv} {tr}: exit {p.returncode}, "
                              f"stdout {p.stdout!r}, want {want!r} {p.stderr.strip()[-160:]}")
    print(f"signed_division: {runs} runs, {bad} failed")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
