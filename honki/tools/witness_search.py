#!/usr/bin/env python3
"""Bounded witness search for the proof-phase rejection cases.

For each case with `phase: "proof"`, builds it with `honkc build --witness`
(every decidable obligation honki records runs as a check that reports
`honk-witness <kind> <line>:<col>`) and runs it: first `main()` as written,
then a harness per top-level function or proof with scalar parameters,
called with each tuple of small literals. A run is a witness when the first
obligation it finds false is the case's (at its line and column), after the
called function's own `requires` and parameter refinements held (they are
checked first, so a run breaking them reports them instead).

Usage: witness_search.py <honkc> <repo> <out.json>
"""
import itertools, json, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

HONKC, REPO, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
WORK = tempfile.mkdtemp(prefix="witness-", dir=os.path.join(REPO, "build"))
SIGNED = [0, 1, -1, 2, 3, 5, 7, 8, -2, 10, 4, 6, 9, 11, 100, -5, -10, 1000]
UNSIGNED = [v for v in SIGNED if v >= 0] + [255, 65535]
SCALAR = re.compile(r"^(i8|i16|i32|i64|u8|u16|u32|u64|bool)\b")
FN = re.compile(r"^(?:verified\([^)]*\)\s+)?(?:pub\s+)?(?:spec\s+)?(fn|proof)\s+(\w+)\s*(<[^>]*>)?\s*\(", re.M)
MSG = re.compile(r"honk-witness (\S+) (\d+):(\d+)")


def frontmatter(src):
    fm = {}
    for line in src.split("\n---", 1)[0].splitlines():
        m = re.match(r'^(\w+):\s*(.*)$', line)
        if m:
            fm[m.group(1)] = m.group(2).strip().strip('"')
    return fm


def balanced(src, i, open_c, close_c):
    """Index just past the group opening at src[i]."""
    depth = 0
    while i < len(src):
        c = src[i]
        if c == '"':
            i = src.index('"', i + 1) if '"' in src[i + 1:] else len(src)
        elif c == open_c:
            depth += 1
        elif c == close_c:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return len(src)


def split_top(text):
    parts, depth, cur = [], 0, ""
    for c in text:
        if c in "([{<":
            depth += 1
        elif c in ")]}>":
            depth -= 1
        if c == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += c
    if cur.strip():
        parts.append(cur)
    return parts


def signature(src, m):
    """(kind, name, generic, params, row) of the declaration matched at m."""
    open_paren = m.end() - 1
    close = balanced(src, open_paren, "(", ")")
    params = []
    for p in split_top(src[open_paren + 1:close - 1]):
        p = p.strip()
        pm = re.match(r"^(?:var\s+)?(\w+)\s*:\s*(.*)$", p, re.S)
        params.append((pm.group(1), pm.group(2).strip()) if pm else (p, "?"))
    # The row, if any, before the body or the contracts.
    rest = src[close:close + 400]
    rm = re.match(r"\s*(->\s*[^/{;]*?)?\s*(/\s*\{[^}]*\})?", rest)
    row = rm.group(2) if rm and rm.group(2) else None
    return m.group(1), m.group(2), m.group(3), params, row


def main_span(src):
    m = re.search(r"^program\s+main\s*\(", src, re.M)
    if not m:
        return None
    i = balanced(src, m.end() - 1, "(", ")")
    while i < len(src):
        if src[i] == "/":
            j = src.index("{", i)
            i = balanced(src, j, "{", "}")
            continue
        if src[i] == "{":
            return m.start(), balanced(src, i, "{", "}")
        i += 1
    return None


def values(ty):
    if ty.startswith("bool"):
        return [False, True]
    return UNSIGNED if ty.startswith("u") else SIGNED


def lit(v, ty):
    if isinstance(v, bool):
        return "true" if v else "false"
    return str(v)


def run(src, mode, tag):
    d = os.path.join(WORK, tag)
    os.makedirs(d, exist_ok=True)
    path, exe = os.path.join(d, "case.honk"), os.path.join(d, "x")
    with open(path, "w") as f:
        f.write(src)
    if os.path.exists(exe):
        os.remove(exe)
    b = subprocess.run([HONKC, "build", "--trust=unverified", "-O0", mode, path, "-o", exe, "--stdlib", os.path.join(REPO, "stdlib")],
                       capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120, cwd=d)
    if not os.path.exists(exe):
        err = [l for l in b.stderr.splitlines() + b.stdout.splitlines() if "warning" not in l]
        return {"build": False, "err": (err[0] if err else "")[:200]}
    try:
        r = subprocess.run([exe], capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=10, cwd=d)
        out, status = r.stderr, r.returncode
    except subprocess.TimeoutExpired:
        return {"build": True, "timeout": True}
    m = MSG.search(out)
    if m:
        return {"build": True, "kind": m.group(1), "line": int(m.group(2)), "col": int(m.group(3))}
    first = out.splitlines()[0] if out else ""
    return {"build": True, "status": status, "err": first[:200]}


def decl_line(src, name):
    m = re.search(r"^(?:verified\([^)]*\)\s+)?(?:pub\s+)?(?:spec\s+)?(?:fn|proof)\s+" + name + r"\b", src, re.M)
    return src[:m.start()].count("\n") + 1 if m else -1


def judge(r, line, col, src, entry):
    """'exact', 'near' (same line and kind, other column), 'callsite'
    (callee's requires reported, case line calls it), 'blocked' (the entry's
    own requires or refinement failed), or None."""
    if "kind" not in r:
        return None
    if r["line"] == line and r["col"] == col:
        return "exact"
    lines = src.split("\n")
    if r["kind"] in ("requires", "refinement-parameter"):
        # Which function's clause fired: the declaration at or before it.
        best, best_line = None, -1
        for m in FN.finditer(src):
            dl = src[:m.start()].count("\n") + 1
            if dl <= r["line"] and dl > best_line:
                best, best_line = m.group(2), dl
        if entry is not None and best == entry:
            return "blocked"
        if best and line - 1 < len(lines) and re.search(r"\b" + best + r"\s*\(", lines[line - 1]):
            return "callsite"
    if r["line"] == line:
        return "near"
    return None


def search(case):
    src = open(os.path.join(REPO, case)).read()
    fm = frontmatter(src)
    line, col = int(fm["line"]), int(fm["column"])
    tag = case.replace("/", "_")[:-5]
    tried = []
    res = {"case": case, "want": f"{line}:{col}", "message": fm.get("message", "")}
    for mode in ("--witness", "--witness-proofs"):
        r = run(src, mode, tag + mode)
        tried.append(("main()", mode, r))
        j = judge(r, line, col, src, None)
        if j in ("exact", "near", "callsite"):
            res.update(witness="main()", mode=mode, match=j, got=r)
            return res
    span = main_span(src)
    blocked = 0
    calls = 0
    cands = []
    for m in FN.finditer(src):
        kind, name, generic, params, row = signature(src, m)
        if name == "main" or generic:
            continue
        if not all(SCALAR.match(t) for _, t in params):
            cands.append((name, "non-scalar parameters"))
            continue
        cands.append((name, None))
        if span is None:
            continue
        k = len(params)
        n = len(SIGNED)
        while k and n ** k > 200:
            n -= 1
        pools = [values(t)[:max(n, 2)] for _, t in params]
        for tup in itertools.product(*pools):
            args = ", ".join(lit(v, t) for v, (_, t) in zip(tup, params))
            call = f"{name}({args})"
            harness = f"program main() {row or '/ {}'} {{ {call}; }}"
            old = src[span[0]:span[1]]
            harness += "\n" * old.count("\n")
            hsrc = src[:span[0]] + harness + src[span[1]:]
            mode = "--witness-proofs" if kind == "proof" else "--witness"
            r = run(hsrc, mode, f"{tag}_{calls % 8}")
            calls += 1
            j = judge(r, line, col, src, name)
            if j == "blocked":
                blocked += 1
                continue
            if j in ("exact", "near", "callsite"):
                res.update(witness=call, mode=mode, match=j, got=r)
                return res
            if not r.get("build"):
                tried.append((call, mode, r))
                break
    res.update(witness=None, tried=[(c, m, r) for c, m, r in tried[:4]], candidates=cands,
               calls=calls, blocked=blocked)
    return res


def main():
    cases = subprocess.run(["grep", "-rl", 'phase: "proof"', "tests"], cwd=REPO, capture_output=True,
                           text=True).stdout.split()
    cases.sort()
    with ThreadPoolExecutor(16) as ex:
        results = list(ex.map(search, cases))
    with open(OUT, "w") as f:
        json.dump(results, f, indent=1)
    found = [r for r in results if r.get("witness")]
    print(f"{len(found)} of {len(results)} cases have a witness")


main()
