#!/usr/bin/env python3
"""Writes tests/baseline/honki.txt (testing.md "Baselines") from
`honki test --failing`: every case honki does not pass, each in the first
section that fits: `shared` (both compilers list it, in honk0.txt and
honkc.txt), `lag` (a compiler passes it), `unsound` (a rejection honki
accepts), `incomplete`.

Usage: gen_baseline.py <honki> <repo>
"""
import subprocess, sys
from pathlib import Path

HONKI, REPO = sys.argv[1], Path(sys.argv[2]).resolve()


def listed(name):
    out = set()
    for line in (REPO / "tests/baseline" / name).read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            out.add(line.removeprefix("native: "))
    return out


(REPO / "tests/baseline/honki.txt").write_text("")
run = subprocess.run([HONKI, "test", "--root", str(REPO), "--failing"], capture_output=True, text=True)
honk0, honkc = listed("honk0.txt"), listed("honkc.txt")
sections = {"shared": [], "lag": [], "unsound": [], "incomplete": []}
for line in sorted(run.stdout.splitlines()):
    if not line.startswith("FAILING: "):
        continue
    case, _, note = line.removeprefix("FAILING: ").partition(" ")
    if case in honk0 and case in honkc:
        sections["shared"].append(case)
    elif case not in honkc or case not in honk0:
        sections["lag"].append(case)
    elif note:
        sections["unsound"].append(case)
    else:
        sections["incomplete"].append(case)
lines = ["# Known acceptance failures of honki (docs/rules/testing.md#baselines).", ""]
for name, cases in sections.items():
    lines += [f"## {name}"] + cases + [""]
(REPO / "tests/baseline/honki.txt").write_text("\n".join(lines))
print({k: len(v) for k, v in sections.items()})
