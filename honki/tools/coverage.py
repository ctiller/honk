#!/usr/bin/env python3
"""Branch coverage of honki/ by the acceptance suite (testing.md
"Adequacy"), with honk0's source counters (docs/status/coverage.md): builds
honki/main.honk instrumented, runs it over every ok case (`run`), every
rejection case (`check`), and each proof case's witness (`call`), and
reports honki/'s sites by kind.

Usage: coverage.py <build_coverage> <repo> <witnesses.json> <out-dir>
"""
import json, os, re, subprocess, sys
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor

BUILDER, REPO, WJSON, OUT = sys.argv[1], Path(sys.argv[2]).resolve(), sys.argv[3], Path(sys.argv[4]).resolve()
sys.path.insert(0, str(REPO / "crates/honk0/examples"))
from source_coverage_report import report

OUT.mkdir(parents=True, exist_ok=False)
profiles = OUT / "profiles"
profiles.mkdir()
subprocess.run([BUILDER, "honki/main.honk", str(OUT / "honki.c"), "stdlib"], cwd=REPO, check=True)
subprocess.run(["cc", "-O1", "-std=c99", "-w", str(OUT / "honki.c"), str(OUT / "honki.runtime.c"),
                "-o", str(OUT / "honki"), "-lm", "-pthread", "-ldl"], check=True)
env = {**os.environ, "HONK_COVERAGE_DIR": str(profiles)}
honki = str(OUT / "honki")
wit = {r["case"]: r.get("witness") for r in json.load(open(WJSON))}
cases = subprocess.run(["git", "ls-files", "tests/*.honk"], cwd=REPO, capture_output=True, text=True).stdout.split()
jobs = []
for c in cases:
    head = open(REPO / c, encoding="utf-8").read().split("\n---", 1)[0]
    if 'expect: "ok"' in head:
        jobs.append([honki, "run", c, "--fuel", "20000000"])
    elif 'expect: "reject"' in head:
        jobs.append([honki, "check", c])
        w = wit.get(c)
        if w:
            m = re.match(r"(\w+)\((.*)\)$", w)
            jobs.append([honki, "call", c, m.group(1)] + [x.strip() for x in m.group(2).split(",") if x.strip()]
                        + ["--fuel", "2000000"])


def one(cmd):
    try:
        subprocess.run(cmd, cwd=REPO, env=env, capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        pass


with ThreadPoolExecutor(16) as ex:
    list(ex.map(one, jobs))
result = report(sorted(profiles.glob("honkcov-*")), "honki/", REPO)
json.dump(result, open(OUT / "report.json", "w"), indent=1)
kinds = result["by_kind"]
branch = [k for k in kinds if k not in ("statement", "function")]
branch_hit = sum(kinds[k]["hit"] for k in branch)
branch_all = sum(kinds[k]["hit"] + kinds[k]["missed"] for k in branch)
print(json.dumps({k: v for k, v in kinds.items()}, indent=0))
print(f"branch outcomes: {branch_hit}/{branch_all} = {100.0 * branch_hit / max(branch_all, 1):.1f}%")
