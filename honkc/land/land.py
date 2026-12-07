#!/usr/bin/env python3
"""Whether a change may land: monotonic progress over main, case by case.

  honkc/land/land.py --honkc <honkc built from this tree> [--base origin/main]
                     [--base-honkc <honkc built from base>] [--cap <cap.sh>]

The checks follow from what the change touches (`git diff base...HEAD`):

  honkc/ stdlib/   fixed point (two more builds, byte-identical); the
                   acceptance suite on c, x64 and ir at -O0, -O1 and -O2;
                   be/opt, be/x64 isel and be/ra tests; every testdata
                   runner (runners.py); the generated C99 under strict
                   flags with ASan/UBSan and through libtcc (cgate.py) at
                   each level
  tests/           the acceptance suite as above, and honki's
  honki/           honki test, fuzz_gate.sh and metamorphic.py
                   (docs/rules/review.md#gates)
  crates/          cargo fmt --check, clippy -D warnings, cargo test
  always           every changed code file <= 750 lines; no model, vendor
                   or agent name or trailer in base..HEAD's messages

Each check yields the set of cases it fails. The change lands when no
check fails a case that passes on base and no check's count rises; it
need not reach zero (zero is the goal of the work, not of each step).
Base's results are read from <git common dir>/land/<base sha>.json, written when the
base itself landed (shared by every worktree); when absent they are computed from a `git archive` of
base with --base-honkc. A landing writes <git common dir>/land/<HEAD sha>.json for
the next one. Prints one line per check and `land: yes` or `land: NO`.
"""
import argparse, concurrent.futures, json, os, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True  # no __pycache__ in the tree
sys.path.insert(0, str(HERE))
from runners import RUNNERS  # noqa: E402

LEVELS = ["-O0", "-O1", "-O2"]
BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}
CASE_LINE = re.compile(r"^(?:FAIL|KNOWN|UNSUPPORTED|REJECTED|FAILING|PASSES \(listed\)):? +(\S+?)(?::|\s|$)")
NAMES = re.compile(r"\b(claude|anthropic|co-authored-by|generated with)\b", re.I)


class Run:
    def __init__(self, a, root, honkc):
        self.a, self.root, self.honkc = a, Path(root), str(Path(honkc).resolve())
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
        self.res, self.lock = {}, threading.Lock()
        # Acceptance cases write files relative to the tree (a fixed
        # scratch directory): one suite run per tree at a time.
        self.suite_lock = threading.Lock()

    def sh(self, argv, mem="12G", secs=3600, env=None, cwd=None):
        if self.a.cap:
            argv = [self.a.cap, mem, "timeout", str(secs), *argv]
        return subprocess.run([str(x) for x in argv], cwd=cwd or self.root, env=env or self.env,
                              stdin=subprocess.DEVNULL, capture_output=True)

    def put(self, name, cases, count=None, note=""):
        cases = sorted({c.removeprefix("./") for c in cases})
        with self.lock:
            self.res[name] = {"fails": len(cases) if count is None else count, "cases": cases, "note": note}

    def text(self, p):
        return (p.stdout + p.stderr).decode(errors="replace")

    # ---- checks ----
    def suite(self, b, lv):
        with self.suite_lock:
            p = self.sh([self.honkc, "test", *BACKENDS[b], lv, "--stdlib", self.root / "stdlib"], secs=7200)
        t = self.text(p)
        cases = {m.group(1) for l in t.splitlines() if (m := CASE_LINE.match(l))}
        m = re.search(r"honkc test --backend \w+: (\d+) passed, (\d+) failed, (\d+) unsupported, "
                      r"(\d+) rejected by the front end(?:; (\d+) other failure\(s\))?", t)
        if not m:
            cases.add(f"<no summary line, exit {p.returncode}>")
            return self.put(f"suite-{b}{lv}", cases)
        n = sum(int(x or 0) for x in m.groups()[1:])
        self.put(f"suite-{b}{lv}", cases, max(n, len(cases)), m.group(0))

    def program(self, name, path):
        p = self.sh([self.honkc, "run", "-O1", "--stdlib", self.root / "stdlib", path])
        t = self.text(p)
        cases = {l.split(":")[0] for l in t.splitlines() if l.endswith(": prints differently:") or " FAIL" in l}
        if p.returncode != 0 and not cases:
            cases = {f"{path} (exit {p.returncode})"}
        self.put(name, cases)

    def runners(self):
        work = Path(tempfile.mkdtemp(prefix="land-run-"))
        fmt = work / "honkfmt"
        self.sh([self.honkc, "build", "--stdlib", self.root / "stdlib", "honkfmt/main.honk", "-o", fmt])
        bad = {f"{f.relative_to(self.root)} (not in runners.py)"
               for f in self.root.glob("honkc/**/testdata/*/run.py") if str(f.relative_to(self.root)) not in RUNNERS}

        def one(item):
            rel, k, argv = item
            out = work / f"{k}-{rel.replace('/', '_')}"
            argv = [x.format(honkc=self.honkc, out=out, root=self.root, honkfmt=fmt) for x in argv]
            return rel, k, self.sh(["python3", "-B", self.root / rel, *argv], secs=3600).returncode

        items = [(rel, k, argv) for rel, lists in RUNNERS.items() if (self.root / rel).exists()
                 for k, argv in enumerate(lists)]
        with concurrent.futures.ThreadPoolExecutor(4) as ex:
            bad |= {f"{rel}#{k}" for rel, k, rc in ex.map(one, items) if rc != 0}
        shutil.rmtree(work, ignore_errors=True)
        self.put("runners", bad)

    def cgate(self, mode, lv):
        out = Path(tempfile.mkdtemp(prefix=f"land-c{mode}"))
        p = self.sh(["python3", "-B", HERE / "cgate.py", "--honkc", self.honkc, "--root", self.root, "--mode", mode,
                     f"--level={lv}", "--out", out], mem="16G", secs=14400)
        t = self.text(p).splitlines()
        cases = {m.group(1) for l in t if (m := CASE_LINE.match(l))}
        if p.returncode != 0 and not cases:
            cases = {f"<cgate exit {p.returncode}>"}
        shutil.rmtree(out, ignore_errors=True)
        self.put(f"c-{mode}{lv}", {c.replace(str(self.root) + "/", "") for c in cases})

    def fixed_point(self):
        d = Path(tempfile.mkdtemp(prefix="land-fp-"))
        prev, bins = self.honkc, []
        for i in (1, 2):
            o = d / f"s{i}"
            p = self.sh([prev, "build", "--stdlib", self.root / "stdlib", "honkc/main.honk", "-o", o], secs=1800)
            if p.returncode != 0:
                shutil.rmtree(d, ignore_errors=True)
                err = [l for l in self.text(p).splitlines() if "error" in l] or self.text(p).splitlines()[-1:]
                return self.put("fixed-point", {f"stage {i} build exit {p.returncode}: " + " | ".join(err[:3])})
            bins.append(o)
            prev = o
        same = bins[0].read_bytes() == bins[1].read_bytes()
        shutil.rmtree(d, ignore_errors=True)
        self.put("fixed-point", set() if same else {"stage 1 and stage 2 differ"})

    def honki(self):
        exe = Path(tempfile.mkdtemp(prefix="land-honki-")) / "honki"
        p = self.sh([self.honkc, "build", "--admit", "--stdlib", self.root / "stdlib", "honki/driver/main.honk", "-o", exe])
        if p.returncode != 0:
            for n in ("honki-test", "metamorphic"):
                self.put(n, {"honki does not build"})
            return
        p = self.sh([exe, "test", "--root", self.root, "--failing"], mem=self.a.honki_mem, secs=14400)
        t = self.text(p).splitlines()
        self.put("honki-test", {m.group(1) for l in t if (m := CASE_LINE.match(l))},
                 note=next((l for l in t if l.startswith("honki test: ")), f"no summary, exit {p.returncode}"))
        p = self.sh(["python3", self.root / "honki/tools/metamorphic.py", "--honki", exe, "--jobs", "6"],
                    mem=self.a.honki_mem, secs=28800, env=dict(self.env, HONK_CAPPED="1"))
        self.put("metamorphic", {l.split(None, 2)[1] + " " + l.split(None, 2)[2].split()[0]
                                 for l in self.text(p).splitlines() if l.startswith("DIFF ") and len(l.split()) > 2})

    def fuzz(self):
        env = dict(self.env, HONKC=self.honkc, STDLIB=str(self.root / "stdlib"))
        p = self.sh(["bash", self.root / "honki/tools/fuzz_gate.sh", "100000"], mem="16G", secs=7200, env=env)
        t = self.text(p).splitlines()
        bad = {l.split(":")[0] for l in t if re.search(r": FAIL\b", l)}
        self.put("honki-fuzz", bad or ({f"exit {p.returncode}"} if p.returncode else set()))

    def cargo(self):
        bad = set()
        for argv in (["cargo", "fmt", "--all", "--", "--check"],
                     ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
                     ["cargo", "test", "--workspace", "--no-fail-fast"]):
            if self.sh(argv, mem="16G", secs=7200).returncode != 0:
                bad.add(" ".join(argv[:2]))
        self.put("cargo", bad)


def git(root, *argv):
    return subprocess.run(["git", *argv], cwd=root, capture_output=True, text=True, check=True).stdout


def plan(changed):
    hc = any(f.startswith(("honkc/", "stdlib/")) and not f.startswith("honkc/land/") for f in changed)
    tests = any(f.startswith("tests/") for f in changed)
    hk = any(f.startswith("honki/") for f in changed) or tests
    jobs = []
    if hc:
        jobs.append(("fixed-point", lambda r: r.fixed_point()))
    if hc or tests:
        jobs += [(f"suite-{b}{lv}", lambda r, b=b, lv=lv: r.suite(b, lv)) for b in BACKENDS for lv in LEVELS]
    if hc:
        jobs += [("opt", lambda r: r.program("opt", "honkc/be/opt/test.honk")),
                 ("isel", lambda r: r.program("isel", "honkc/be/x64/isel_test.honk")),
                 ("ra", lambda r: r.program("ra", "honkc/be/ra/test.honk")),
                 ("runners", lambda r: r.runners())]
        jobs += [(f"c-{m}{lv}", lambda r, m=m, lv=lv: r.cgate(m, lv)) for m in ("sanitize", "jit") for lv in LEVELS]
    if hk:
        jobs += [("honki", lambda r: r.honki()), ("honki-fuzz", lambda r: r.fuzz())]
    # cargo test's repo gates read docs/, tests/ and every .honk file, not
    # only crates/.
    if changed:
        jobs.append(("cargo", lambda r: r.cargo()))
    return jobs


def run_jobs(r, jobs, n):
    t0 = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(n) as ex:
        list(ex.map(lambda j: j[1](r), jobs))
    return round(time.monotonic() - t0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--base-honkc")
    ap.add_argument("--cap")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--honki-mem", default="8G")
    a = ap.parse_args()
    root = Path(git(Path.cwd(), "rev-parse", "--show-toplevel").strip())
    base = git(root, "rev-parse", a.base).strip()
    head = git(root, "rev-parse", "HEAD").strip()
    changed = [f for f in git(root, "diff", "--name-only", f"{base}...HEAD").splitlines() if f]
    jobs = plan(changed)
    names = [j[0] for j in jobs]
    print(f"land: {len(changed)} changed file(s) over {base[:9]}; checks: {', '.join(names) or 'none'}", flush=True)

    # Instant checks: size cap, neutrality.
    static = set()
    # A file already over the cap on base is worse only if it grew.
    for f in changed:
        p = root / f
        if p.suffix not in (".honk", ".rs", ".py") or not p.exists():
            continue
        n = sum(1 for _ in open(p, errors="replace"))
        if n > 750:
            was = subprocess.run(["git", "show", f"{base}:{f}"], cwd=root, capture_output=True, text=True, errors="replace")
            if was.returncode != 0 or n > len(was.stdout.splitlines()):
                static.add(f"{f} over 750 lines")
    for line in git(root, "log", "--format=%H %B", f"{base}..HEAD").splitlines():
        if NAMES.search(line):
            static.add(f"message: {line.strip()[:80]}")

    # Records are shared by every worktree of the repository.
    rec_dir = (root / git(root, "rev-parse", "--git-common-dir").strip()).resolve() / "land"
    rec_dir.mkdir(parents=True, exist_ok=True)
    base_rec = rec_dir / f"{base}.json"
    cand = Run(a, root, a.honkc)
    threads = [threading.Thread(target=lambda: print(f"land: candidate checks took {run_jobs(cand, jobs, a.jobs)}s",
                                                     flush=True))]
    bres = json.loads(base_rec.read_text()) if base_rec.exists() else None
    tmp = None
    if bres is None or any(n not in bres for n in cand_names(names)):
        if not a.base_honkc:
            sys.exit(f"land: no record {base_rec} for base's checks; pass --base-honkc (a honkc built from base)")
        tmp = Path(tempfile.mkdtemp(prefix="land-base-"))
        subprocess.run(f"git archive {base} | tar -x -C {tmp}", shell=True, cwd=root, check=True)
        b = Run(a, tmp, a.base_honkc)
        bjobs = [j for j in jobs if j[0] != "fixed-point"]
        threads.append(threading.Thread(target=lambda: run_jobs(b, bjobs, a.jobs)))
    fp = [j for j in jobs if j[0] == "fixed-point"]
    jobs[:] = [j for j in jobs if j[0] != "fixed-point"]
    if fp:  # two honkc builds: alone, so nothing else competes for memory
        print(f"land: fixed point took {run_jobs(cand, fp, 1)}s", flush=True)
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if tmp:
        bres = dict(bres or {}, **b.res)
        base_rec.write_text(json.dumps(bres, indent=1))
        shutil.rmtree(tmp, ignore_errors=True)

    def regressed(n):
        c, bb = cand.res[n], (bres or {}).get(n)
        if n == "fixed-point" or bb is None:
            return c["fails"] > 0, []
        # A base record that does not name each of its failures (an older
        # runner) is compared by count alone.
        named = len(bb["cases"]) >= bb["fails"]
        new = sorted(set(c["cases"]) - set(bb["cases"])) if named else []
        return bool(new or c["fails"] > bb["fails"]), new

    # A check that came out worse runs once more, alone: a case that fails
    # only beside the other checks (a timeout under load) is reported as
    # flaky, not as a regression.
    by_name = dict(jobs)
    flaky = set()
    for n in sorted(cand.res):
        if n != "fixed-point" and regressed(n)[0]:
            job = "honki" if n in ("honki-test", "metamorphic") else n
            if job in by_name:
                by_name[job](cand)
                if not regressed(n)[0]:
                    flaky.add(n)

    worse = len(static)
    for s in sorted(static):
        print(f"WORSE   {s}")
    for n in sorted(cand.res):
        c, bb = cand.res[n], (bres or {}).get(n)
        bad, new = regressed(n)
        worse += bad
        if bad:
            print(f"WORSE   {n}: {bb['fails'] if bb else '-'} -> {c['fails']}; newly failing: {', '.join((new or c['cases'])[:20])}")
        elif bb is None or n == "fixed-point":
            print(f"ok      {n}: {c['fails']}")
        else:
            tag = "better " if c["fails"] < bb["fails"] else "same   "
            print(f"{tag} {n}: {bb['fails']} -> {c['fails']}" + (" (failed beside the other checks, passed alone: flaky under load)" if n in flaky else ""))
    (rec_dir / f"{head}.json").write_text(json.dumps(dict(bres or {}, **cand.res), indent=1))
    print("land: yes, monotonic" if not worse else "land: NO")
    return 1 if worse else 0


def cand_names(names):
    out = []
    for n in names:
        out += ["honki-test", "metamorphic"] if n == "honki" else [] if n == "fixed-point" else [n]
    return out


if __name__ == "__main__":
    sys.exit(main())
