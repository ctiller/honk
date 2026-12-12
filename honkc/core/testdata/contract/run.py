#!/usr/bin/env python3
"""The contract's probes (honkc/CONTRACT.md §3): what bce closes, pinned.

Each case marks a line with what must be so of the checks on it:
  // closed    a `closed` fact derived by bce, and no check left open
  // kept      a check left open (an index, slice, overflow or conversion check)
  // open      no `closed` fact derived by bce (a check --checks does not list)
  // unsigned  an `unsigned` fact derived by bce (a signed `/`, `%`, `>>`)
  // signed    no such fact
read from `honkc build --facts --checks`. The case then runs and must exit 0.
A case under reject/ begins `// reject: <text>`: `honkc check` must refuse it
with <text> among its errors.

  honkc/core/testdata/contract/run.py --honkc <honkc> [--stdlib <dir>] [case.honk ...]
"""
import argparse, os, re, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--stdlib", default=str(ROOT / "stdlib"))
    ap.add_argument("cases", nargs="*")
    a = ap.parse_args()
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    bad = n = 0
    for case in [Path(c).resolve() for c in a.cases] or sorted(HERE.glob("*.honk")):
        errs = []
        with tempfile.TemporaryDirectory() as d:
            exe = Path(d) / "x"
            p = subprocess.run([a.honkc, "build", "--trust=unverified", "-O0", "--facts", "--checks", "--stdlib", a.stdlib, str(case), "-o", str(exe)],
                               capture_output=True, text=True, env=env)
            if p.returncode != 0:
                errs.append(f"build exit {p.returncode}: {p.stderr[-600:]}")
            else:
                r = subprocess.run([str(exe)], capture_output=True, text=True, stdin=subprocess.DEVNULL)
                if r.returncode != 0:
                    errs.append(f"run exit {r.returncode}")
        facts, opened = {}, set()
        for l in p.stderr.splitlines():
            w = l.split("\t")[0].split()
            if len(w) >= 6 and w[0] == "FACT" and w[5].startswith(str(case) + ":"):
                facts.setdefault(int(w[5].rsplit(":", 2)[1]), set()).add((w[1], w[2]))
            elif len(w) >= 4 and w[0] == "CHK" and w[2] == "0" and w[3].startswith(str(case) + ":"):
                opened.add(int(w[3].rsplit(":", 2)[1]))
        for i, src in enumerate(case.read_text().split("\n"), 1):
            m = re.search(r"// (closed|kept|open|unsigned|signed)\s*$", src)
            if not m:
                continue
            n += 1
            got = facts.get(i, set())
            want = m.group(1)
            ok = {"closed": ("closed", "bce") in got and i not in opened, "kept": i in opened,
                  "open": ("closed", "bce") not in got,
                  "unsigned": ("unsigned", "bce") in got, "signed": ("unsigned", "bce") not in got}[want]
            if not ok:
                errs.append(f"line {i}: not {want}: {src.strip()}  (facts {sorted(got)}, open {i in opened})")
        for e in errs:
            print(f"FAIL {case.name}: {e}")
        bad += len(errs)
    for case in [] if a.cases else sorted((HERE / "reject").glob("*.honk")):
        n += 1
        want = case.read_text().split("\n")[0].removeprefix("// reject: ")
        p = subprocess.run([a.honkc, "check", "--stdlib", a.stdlib, str(case)], capture_output=True, text=True, env=env)
        if p.returncode == 0 or want not in p.stderr:
            print(f"FAIL reject/{case.name}: exit {p.returncode}, want `{want}`: {p.stderr[-300:]}")
            bad += 1
    print(f"contract: {n} marked lines, {bad} failure(s)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
