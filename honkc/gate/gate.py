#!/usr/bin/env python3
"""The whole gate, judged against zero: nothing is compared with main, no
failure is excused by a baseline, a skip or an "unsupported" verdict.

Each item prints PASS or FAIL with its count; the last line is the total.
The exit status is 0 only if every item passed.

  honkc/gate/gate.py --honkc <honkc> [--cap <cap.sh>] [--only item,...]

Items:
  noenv     honkc reads no environment variable (noenv.py)
  evidence  the evidence rule is enforced with no switch (evidence.py)
  levels    -O0/-O1/-O2 keep the checks each must keep, every backend (levels.py)
  suite-<backend>-<level>  the acceptance suite on c, x64 and ir at -O0, -O1
            and -O2: every FAIL, every KNOWN (a baseline-excused failure),
            every front-end reject, every unsupported case, and every
            expect "ok" case the runner did not run counts
  opt, isel, ra  be/opt's goldens, be/x64's isel test, be/ra's tests
  runners   every honkc/**/testdata/*/run.py: one not listed in RUNNERS
            below with its invocation fails as "not gated"
  caps      every honkc .honk file at most 750 lines
  repo      cargo fmt --check, cargo clippy -D warnings, cargo test --workspace
            (repo_gates included)
  branches  every worktree whose head has commits not on origin/main, or
            that has uncommitted changes: unlanded work
"""
import argparse, os, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE = ROOT / "honkc" / "gate"
LEVELS = ["-O0", "-O1", "-O2"]
BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}
# Each gated testdata runner: its argv after `python3 <run.py>`, with
# {honkc} and {out} substituted. A runner missing here fails the gate.
RUNNERS = {}


class Gate:
    def __init__(self, a):
        self.a = a
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
        self.results = []

    def run(self, argv, mem="12G", secs=3600, cwd=ROOT):
        if self.a.cap:
            argv = [self.a.cap, mem, "timeout", str(secs), *argv]
        return subprocess.run([str(x) for x in argv], cwd=cwd, env=self.env,
                              stdin=subprocess.DEVNULL, capture_output=True)

    def record(self, item, fails, detail=()):
        self.results.append((item, fails))
        print(f"{'PASS' if fails == 0 else 'FAIL'} {item}: {fails} failure(s)", flush=True)
        for d in list(detail)[:40]:
            print(f"    {d}", flush=True)

    def script(self, item, name, extra=()):
        p = self.run(["python3", GATE / name, *extra])
        out = p.stdout.decode(errors="replace").splitlines()
        fails = sum(1 for l in out if l.startswith("FAIL"))
        if p.returncode != 0 and fails == 0:
            fails = 1
        self.record(item, fails, [l for l in out if l.startswith("FAIL")] or out[-3:] if fails else ())

    def honkc_args(self):
        return ["--honkc", self.a.honkc, "--stdlib", ROOT / "stdlib"] + (["--cap", self.a.cap] if self.a.cap else [])

    def suite(self, backend, level):
        p = self.run([self.a.honkc, "test", *BACKENDS[backend], level, "--stdlib", ROOT / "stdlib"], secs=7200)
        out = p.stdout.decode(errors="replace")
        err = p.stderr.decode(errors="replace").splitlines()
        bad = [l for l in err if l.startswith(("FAIL", "KNOWN"))]
        fails = len(bad)
        detail = list(bad)
        if backend != "c":
            m = re.search(r"(\d+) passed, (\d+) failed, (\d+) unsupported, (\d+) rejected by the front end", out)
            if not m:
                self.record(f"suite-{backend}{level}", 1, ["no summary line: " + out[-200:]])
                return
            passed, failed, unsup, front = map(int, m.groups())
            ran = passed + failed + unsup + front
            unrun = ok_cases() - ran
            fails = failed + unsup + front + max(unrun, 0)
            detail += [f"{unsup} unsupported", f"{front} rejected by the front end",
                       f"{unrun} expect-ok cases not run"]
        elif p.returncode != 0 and fails == 0:
            fails = 1
            detail.append(f"exit {p.returncode}: {out[-200:]}")
        self.record(f"suite-{backend}{level}", fails, detail)

    def program(self, item, path, ok_rc=0):
        p = self.run([self.a.honkc, "run", "-O1", "--stdlib", ROOT / "stdlib", path])
        tail = (p.stdout + p.stderr).decode(errors="replace").strip().splitlines()[-3:]
        self.record(item, 0 if p.returncode == ok_rc else 1, tail if p.returncode != ok_rc else ())

    def runners(self):
        found = sorted(ROOT.glob("honkc/**/testdata/*/run.py"))
        fails, detail = 0, []
        for r in found:
            rel = str(r.relative_to(ROOT))
            if rel not in RUNNERS:
                fails += 1
                detail.append(f"not gated: {rel}")
                continue
            out = ROOT / "target" / "gate" / rel.replace("/", "_")
            argv = [x.format(honkc=self.a.honkc, out=out) for x in RUNNERS[rel]]
            p = self.run(["python3", r, *argv])
            if p.returncode != 0:
                fails += 1
                detail.append(f"failed: {rel}: {(p.stdout + p.stderr).decode(errors='replace').strip()[-160:]}")
        self.record("runners", fails, detail)

    def caps(self):
        over = []
        for f in sorted(ROOT.glob("honkc/**/*.honk")):
            n = f.read_bytes().count(b"\n")
            if n > 750:
                over.append(f"{f.relative_to(ROOT)}: {n} lines")
        self.record("caps", len(over), over)

    def repo(self):
        fails, detail = 0, []
        for argv in (["cargo", "fmt", "--all", "--", "--check"],
                     ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
                     ["cargo", "test", "--workspace", "--no-fail-fast"]):
            p = self.run(argv, secs=7200)
            if p.returncode != 0:
                fails += 1
                text = (p.stdout + p.stderr).decode(errors="replace")
                bad = [l for l in text.splitlines() if "FAILED" in l or "panicked" in l or l.startswith("error")]
                detail.append(f"{' '.join(argv[:2])}: exit {p.returncode}; " + "; ".join(bad[:6])[:300])
        self.record("repo", fails, detail)

    def branches(self):
        # Work in progress lives in worktrees: each worktree whose head, or
        # whose uncommitted changes, are not on origin/main.
        text = subprocess.run(["git", "worktree", "list", "--porcelain"],
                              cwd=ROOT, capture_output=True, text=True).stdout
        detail = []
        for block in text.strip().split("\n\n"):
            fields = dict(l.split(" ", 1) for l in block.splitlines() if " " in l)
            path, head = fields.get("worktree"), fields.get("HEAD")
            if not path or not head or not Path(path).exists():
                continue
            n = subprocess.run(["git", "rev-list", "--count", f"origin/main..{head}"],
                               cwd=ROOT, capture_output=True, text=True).stdout.strip()
            dirty = subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"],
                                   cwd=path, capture_output=True, text=True).stdout.strip()
            if (n and n != "0") or dirty:
                detail.append(f"{path}: {n} commit(s) not on origin/main"
                              + (", uncommitted changes" if dirty else ""))
        self.record("branches", len(detail), detail)


def ok_cases():
    n = 0
    for f in (ROOT / "tests").rglob("*.honk"):
        head = f.read_text(errors="replace")[:4000]
        if head.startswith("---") and re.search(r'^expect:\s*"ok"', head, re.M):
            n += 1
    return n


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--cap", default=None)
    ap.add_argument("--only", default=None)
    a = ap.parse_args()
    g = Gate(a)
    items = [("noenv", lambda: g.script("noenv", "noenv.py")),
             ("evidence", lambda: g.script("evidence", "evidence.py", g.honkc_args())),
             ("levels", lambda: g.script("levels", "levels.py", g.honkc_args()))]
    for b in BACKENDS:
        for lv in LEVELS:
            items.append((f"suite-{b}{lv}", lambda b=b, lv=lv: g.suite(b, lv)))
    items += [("opt", lambda: g.program("opt", "honkc/be/opt/test.honk")),
              ("isel", lambda: g.program("isel", "honkc/be/x64/isel_test.honk")),
              ("ra", lambda: g.program("ra", "honkc/be/ra/test.honk")),
              ("runners", g.runners), ("caps", g.caps), ("repo", g.repo), ("branches", g.branches)]
    only = set(a.only.split(",")) if a.only else None
    for name, fn in items:
        if only is None or name in only or any(name.startswith(o) for o in only):
            fn()
    total = sum(f for _, f in g.results)
    print(f"gate: {len(g.results)} items, {sum(1 for _, f in g.results if f)} failing, {total} failure(s)")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
