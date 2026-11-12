#!/usr/bin/env python3
"""Writes tests/baseline/honki.txt (testing.md "Baselines") from the
results of run_cases.py and run_rejects.py: every ok and rejection case
honki does not pass, each in the first section that fits: `shared` (both
compilers list it too), `lag` (honkc passes it), `unsound` (a rejection
honki accepts), `incomplete`.

Usage: gen_baseline.py <repo> <ok.json> <rejects.json>
"""
import json, sys
from pathlib import Path

REPO = Path(sys.argv[1])


def listed(name):
    out = set()
    for line in (REPO / "tests/baseline" / name).read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            out.add(line.removeprefix("native: "))
    return out


honk0, honkc = listed("honk0.txt"), listed("honkc.txt")
failing = []
for r in json.load(open(sys.argv[2])):
    if r["verdict"] != "pass":
        failing.append((r["case"], False))
for r in json.load(open(sys.argv[3])):
    if r["verdict"] not in ("match", "witness confirmed"):
        failing.append((r["case"], r["verdict"] == "accepted"))
sections = {"shared": [], "lag": [], "unsound": [], "incomplete": []}
for case, unsound in sorted(failing):
    if case in honk0 and case in honkc:
        sections["shared"].append(case)
    elif case not in honkc:
        sections["lag"].append(case)
    elif unsound:
        sections["unsound"].append(case)
    else:
        sections["incomplete"].append(case)
lines = ["# Known acceptance failures of honki (docs/rules/testing.md#baselines).", ""]
for name, cases in sections.items():
    lines.append(f"## {name}")
    lines.extend(cases)
    lines.append("")
(REPO / "tests/baseline/honki.txt").write_text("\n".join(lines))
print({k: len(v) for k, v in sections.items()})
