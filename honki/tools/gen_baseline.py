#!/usr/bin/env python3
"""Writes tests/baseline/honki.txt (testing.md "Baselines") from
`honki test --failing`: every case honki does not pass, each in the first
section that fits (testing.md): `shared` (both compilers list it, in
honk0.txt and honkc.txt), `lag` (another implementation passes it with
every phase checked: honkc, or honk0 for a parse or typecheck rejection,
since honk0 admits proofs and never checks the proof phase), `unsound` (a
rejection honki accepts), `incomplete`.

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


def checked_by_honk0(case):
    """Whether honk0 checks every phase of the case: a parse or typecheck
    rejection (it admits proofs, so an ok case or a proof rejection may
    pass there unchecked)."""
    head = (REPO / case).read_text().split("\n---", 1)[0]
    return 'expect: "reject"' in head and ('phase: "parse"' in head or 'phase: "typecheck"' in head)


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
    elif case not in honkc or (case not in honk0 and checked_by_honk0(case)):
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
