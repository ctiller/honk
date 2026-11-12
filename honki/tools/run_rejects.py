#!/usr/bin/env python3
"""Runs honki over the rejection cases (testing.md). A parse or typecheck
case must be rejected by `honki check` at its line and column (and its
message is compared too); a proof case must be accepted by the checker and
confirmed by a witness: `honki call` on the call given (witnesses.json from
witness_search.py) records the obligation at its line and column false.

Usage: run_rejects.py <honki> <repo> <witnesses.json> <out.json>
"""
import json, os, re, subprocess, sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

HONKI, REPO, WJSON, OUT = sys.argv[1:5]
WIT = {r["case"]: r.get("witness") for r in json.load(open(WJSON))}


def fm(src, key):
    m = re.search(r'^' + key + r':\s*(.*)$', src.split("\n---", 1)[0], re.M)
    return m.group(1).strip() if m else None


def run(case):
    src = open(os.path.join(REPO, case), encoding="utf-8").read()
    phase = (fm(src, "phase") or "").strip('"')
    want = f'{fm(src, "line")}:{fm(src, "column")}'
    msg = (fm(src, "message") or "").strip('"').replace('\\"', '"').replace("\\\\", "\\")
    p = subprocess.run([HONKI, "check", case], cwd=REPO, capture_output=True, text=True, timeout=60)
    err = p.stderr.strip()
    r = {"case": case, "phase": phase, "want": want}
    if p.returncode == 2:
        r["verdict"] = "unsupported"; r["why"] = err[-120:]; return r
    if phase in ("parse", "typecheck"):
        if p.returncode == 0:
            r["verdict"] = "accepted"; return r
        m = re.search(r":(\d+):(\d+): error: (.*)$", err)
        got = f"{m.group(1)}:{m.group(2)}" if m else "?"
        r["got"] = err[-160:]
        if got == want:
            r["verdict"] = "match" if msg in (m.group(3) if m else "") else "match place, other message"
        else:
            r["verdict"] = "rejected elsewhere"
        return r
    # proof phase
    if p.returncode != 0:
        r["verdict"] = "checker rejects"; r["got"] = err[-160:]; return r
    w = WIT.get(case)
    if not w:
        r["verdict"] = "no witness given"; return r
    mm = re.match(r"(\w+)\((.*)\)$", w)
    args = [x.strip() for x in mm.group(2).split(",") if x.strip()]
    q = subprocess.run([HONKI, "call", case, mm.group(1)] + args + ["--fuel", "2000000"], cwd=REPO,
                       capture_output=True, text=True, timeout=60)
    falses = re.findall(r"obligation (\S+) (\d+:\d+) (false|undefined)", q.stderr)
    places = [pl for _, pl, _ in falses]
    if want in places: r["verdict"] = "witness confirmed"
    elif any(pl.split(":")[0] == want.split(":")[0] for pl in places): r["verdict"] = "witness: same line, other column"
    else: r["verdict"] = "witness not confirmed"; r["got"] = q.stderr.strip()[-200:]
    return r


cases = subprocess.run(["grep", "-rl", '^expect: "reject"', "tests"], cwd=REPO, capture_output=True,
                       text=True).stdout.split()
with ThreadPoolExecutor(16) as ex:
    results = list(ex.map(run, sorted(cases)))
json.dump(results, open(OUT, "w"), indent=1)
c = Counter((r["phase"], r["verdict"]) for r in results)
for k in sorted(c): print(f"{c[k]:5} {k[0]:10} {k[1]}")
