#!/usr/bin/env python3
"""Branch coverage of honki/ by the acceptance suite (testing.md
"Adequacy"), with honk0's source counters (docs/status/coverage.md): builds
the honki binary instrumented and runs `honki test`.

Usage: coverage.py <build_coverage> <repo> <out-dir>
"""
import json, os, subprocess, sys
from pathlib import Path

BUILDER, REPO, OUT = sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
sys.path.insert(0, str(REPO / "crates/honk0/examples"))
from source_coverage_report import report

OUT.mkdir(parents=True, exist_ok=False)
profiles = OUT / "profiles"
profiles.mkdir()
subprocess.run([BUILDER, "honki/driver/main.honk", str(OUT / "honki.c"), "stdlib"], cwd=REPO, check=True)
subprocess.run(["cc", "-O1", "-std=c99", "-w", str(OUT / "honki.c"), str(OUT / "honki.runtime.c"),
                "-o", str(OUT / "honki"), "-lm", "-pthread", "-ldl"], check=True)
run = subprocess.run([str(OUT / "honki"), "test", "--root", str(REPO)], cwd=REPO, capture_output=True, text=True,
                     env={**os.environ, "HONK_COVERAGE_DIR": str(profiles)})
print(run.stdout.strip().splitlines()[-1])
result = report(sorted(profiles.glob("honkcov-*")), "", REPO)
json.dump(result, open(OUT / "report.json", "w"), indent=1)
# The package's files are named by absolute path, the driver's relative.
lib = str(REPO / "honki") + "/"
def part_of(f):
    if f.startswith(lib): return f[len(lib):].split("/")[0]
    if f.startswith("honki/"): return f[len("honki/"):].split("/")[0]
    return None
totals = {}
for s in result["records"]:
    part = part_of(s["file"])
    if part is None or s["kind"] in ("statement", "function"):
        continue
    t = totals.setdefault(part, [0, 0, 0])
    if not s["emitted"]: t[2] += 1
    elif s["hits"] > 0: t[0] += 1
    else: t[1] += 1
hit = sum(t[0] for t in totals.values()); missed = sum(t[1] for t in totals.values())
print(f"honki/ branch outcomes: {hit} hit, {missed} missed: {100.0 * hit / max(hit + missed, 1):.1f}%")
for part, t in sorted(totals.items()):
    print(f"  {part}: {t[0]} of {t[0] + t[1]} ({t[2]} unmeasured)")
