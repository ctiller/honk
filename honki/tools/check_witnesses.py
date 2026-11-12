#!/usr/bin/env python3
"""Replays the witnesses witness_search.py found through honki: for each
proof-phase case honki can read, runs `honki call` on the witness and
reports whether honki records the case's obligation false at its line and
column.

Usage: check_witnesses.py <honki> <repo> <witnesses.json>
"""
import json, re, subprocess, sys
from collections import Counter

HONKI, REPO, WJSON = sys.argv[1], sys.argv[2], sys.argv[3]
results = Counter()
for r in json.load(open(WJSON)):
    if not r.get("witness"):
        continue
    m = re.match(r"(\w+)\((.*)\)$", r["witness"])
    name, args = m.group(1), [x.strip() for x in m.group(2).split(",") if x.strip()]
    p = subprocess.run([HONKI, "call", r["case"], name] + args + ["--fuel", "1000000"], cwd=REPO,
                       capture_output=True, text=True, timeout=60)
    if p.returncode == 2 and "outside the subset" in p.stderr:
        results["outside honki's subset"] += 1
        continue
    falses = re.findall(r"obligation (\S+) (\d+:\d+) (false|undefined)", p.stderr)
    want = r["want"]
    if any(place == want for _, place, _ in falses):
        verdict = "honki records it false"
    elif any(place.split(":")[0] == want.split(":")[0] for _, place, _ in falses):
        verdict = "honki records it false (same line, other column)"
    else:
        verdict = "honki does not record it false"
        print(r["case"], r["witness"], want, falses[:3], p.stderr.strip().splitlines()[-1:])
    results[verdict] += 1
for k, v in results.items():
    print(f"{v:4} {k}")
