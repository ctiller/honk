#!/usr/bin/env python3
"""What each optimization level promises, observed (tools §7.1, targets §5.3).

Each program here makes an index, slice or overflow check fail at run time,
behind evidence that claims it cannot: sorry, fuzz, an admitted `requires`,
a `requires` a caller (or its caller) discharges by sorry or fuzz, an
`ensures` assumed by sorry, a global's refinement assumed by sorry, or
`by { runtime_check(); }`. Every backend (C, x64, ir) runs it at -O0, -O1
and -O2. Where the evidence's tier may not drive optimization at that
level, the check must fire: exit status 70, nothing on stdout. Anything
else (a crash, a wrong value, a clean exit) fails.

  honkc/driver/testdata/levels/run.py --honkc <honkc> [--stdlib <dir>]
"""
import argparse, os, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECK_FAILED = 70

# probe: (extra flags, levels at which the check must fire)
PROBES = {
    "sorry_index.honk": ([], ["-O0", "-O1"]),
    "fuzz_index.honk": ([], ["-O0", "-O1"]),
    "admit_requires.honk": (["--admit"], ["-O0", "-O1"]),
    "sorry_overflow.honk": ([], ["-O0", "-O1"]),
    "runtime_check_index.honk": ([], ["-O0", "-O1", "-O2"]),
    "sorry_callsite_requires.honk": ([], ["-O0", "-O1"]),
    "fuzz_callsite_requires.honk": ([], ["-O0", "-O1"]),
    "sorry_requires_chain.honk": ([], ["-O0", "-O1"]),
    "sorry_ensures.honk": ([], ["-O0", "-O1"]),
    "sorry_global_refinement.honk": ([], ["-O0", "-O1"]),
    "sorry_stdlib_requires.honk": ([], ["-O0", "-O1"]),
}
BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--stdlib", default=str(HERE.parents[3] / "stdlib"))
    ap.add_argument("--cap", default=None, help="a capping wrapper: <cap> <mem> timeout <s> cmd...")
    a = ap.parse_args()
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    fails = 0
    runs = 0
    for probe, (extra, must) in PROBES.items():
        for bname, bflags in BACKENDS.items():
            for level in ["-O0", "-O1", "-O2"]:
                cmd = [a.honkc, "run", *bflags, level, *extra, "--stdlib", a.stdlib, str(HERE / probe)]
                if a.cap:
                    cmd = [a.cap, "4G", "timeout", "300", *cmd]
                p = subprocess.run(cmd, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
                runs += 1
                if level not in must:
                    continue
                ok = p.returncode == CHECK_FAILED and p.stdout == b""
                if not ok:
                    fails += 1
                    err = p.stderr.decode(errors="replace").strip().splitlines()
                    print(f"FAIL {probe} {bname} {level}: exit {p.returncode}, "
                          f"stdout {p.stdout[:40]!r}, stderr ...{err[-1][-120:] if err else ''}")
    print(f"levels: {runs} runs, {fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
