#!/usr/bin/env python3
"""Runs honki over the acceptance suite's ok cases and compares each run's
stdout (exactly), exit status, and stderr lines with the case's oracles
(testing.md). A case outside honki's subset is counted apart.

Usage: run_cases.py <honki> <repo> <out.json>
"""
import json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HONKI, REPO, OUT = sys.argv[1], sys.argv[2], sys.argv[3]


def unescape(s):
    """A Honk string literal's bytes, as a str of those bytes (latin-1)."""
    out, i = bytearray(), 0
    simple = {"n": b"\n", "t": b"\t", "r": b"\r", "0": b"\0", "\\": b"\\", '"': b'"', "'": b"'"}
    while i < len(s):
        if s[i] == "\\" and i + 1 < len(s):
            c = s[i + 1]
            if c in simple:
                out += simple[c]; i += 2; continue
            if c == "x":
                out.append(int(s[i + 2:i + 4], 16)); i += 4; continue
        out += s[i].encode("utf-8"); i += 1
    return out.decode("latin-1")


def fm_value(fm, key):
    """A frontmatter key's value: a "..." string, a \"\"\" block, or an int."""
    m = re.search(r'^' + key + r':\s*(.*)$', fm, re.M)
    if not m:
        return None
    v = m.group(1).strip()
    if v.startswith('"""'):
        start = m.end() + 1
        lines = []
        indent = 0
        for line in fm[start:].split("\n"):
            if line.strip() == '"""':
                indent = len(line) - len(line.lstrip())
                break
            lines.append(line)
        return "\n".join(l[indent:] for l in lines).encode("utf-8").decode("latin-1")
    if v.startswith('"'):
        return unescape(v[1:-1])
    return int(v)


def run(case):
    src = open(os.path.join(REPO, case), encoding="utf-8").read()
    fm = src.split("\n---", 1)[0]
    want_out = fm_value(fm, "stdout")
    want_exit = fm_value(fm, "exit") or 0
    want_err = fm_value(fm, "stderr")
    try:
        r = subprocess.run([HONKI, "run", case], cwd=REPO, capture_output=True, timeout=60,
                           stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return {"case": case, "verdict": "timeout"}
    err = r.stderr.decode("utf-8", "replace")
    if r.returncode == 2 and ("outside the subset" in err or "does not define" in err):
        return {"case": case, "verdict": "unsupported", "why": err.strip()[:160]}
    out = r.stdout.decode("latin-1")
    problems = []
    if want_out is not None and out.replace("\r\n", "\n") != want_out:
        problems.append(f"stdout {out[:80]!r} != {want_out[:80]!r}")
    if r.returncode != want_exit:
        problems.append(f"exit {r.returncode} != {want_exit}")
    if want_err:
        for line in want_err.split("\n"):
            if line.strip() and line.strip() not in err:
                problems.append(f"stderr lacks {line.strip()!r}")
    return {"case": case, "verdict": "fail" if problems else "pass", "why": "; ".join(problems)[:300]}


def main():
    cases = subprocess.run(["grep", "-rl", '^expect: "ok"', "tests"], cwd=REPO, capture_output=True,
                           text=True).stdout.split()
    cases.sort()
    with ThreadPoolExecutor(16) as ex:
        results = list(ex.map(run, cases))
    json.dump(results, open(OUT, "w"), indent=1)
    counts = {}
    for r in results:
        counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
    print(len(results), "ok cases:", counts)


main()
