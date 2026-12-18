#!/usr/bin/env python3
"""Whether a change may land: monotonic progress over main, case by case.

  honkc/land/land.py --honkc <honkc built from this tree> [--base origin/main]
                     [--base-honkc <honkc built from base>] [--cap <cap.sh>]
                     [--jobs N] [--width W]

The checks follow from what the change touches (`git diff base...HEAD`):

  honkc/ stdlib/   fixed point (two more builds, byte-identical); the
                   acceptance suite on c, x64 and ir at -O0, -O1 and -O2;
                   be/opt, be/x64 isel, be/ra and be/lower tests; every testdata
                   runner (runners.py); the generated C99 under strict
                   flags with ASan/UBSan and through libtcc (cgate.py) at
                   -O0 (under what was build's default trust, which ran no
                   optional pass, the levels gave one C, checked three
                   times; the C of -O1 and -O2 is the suite's alone to
                   check until
                   tests/effects/funval_check_handled_at_passer_ok.honk
                   compiles to C at them)
  tests/           the acceptance suite as above, and honki's
  honki/           honki test (of tests/, and of honki's own cases,
                   honki/tests/, by --root honki), fuzz_gate.sh and
                   metamorphic.py
                   (docs/rules/review.md#gates)
  crates/          cargo fmt --check, clippy -D warnings, cargo test (its
                   tests through cargo nextest, and its doctests)
  always           every changed code file <= 750 lines; no model, vendor
                   or agent name or trailer in base..HEAD's messages

Each check yields the set of cases it fails. The change lands when no
check fails a case that passes on base and no check's count rises; it
need not reach zero (zero is the goal of the work, not of each step).
Base's results are read from <git common dir>/land/<base sha>.json (or
tree-<base's tree>.json), written when the base itself was gated (shared by
every worktree); when absent they are computed from a `git archive` of base
with --base-honkc. A run writes <git common dir>/land/<HEAD sha>.json and
tree-<HEAD's tree>.json for the next one. Prints one line per check and `land: yes` or `land: NO`.

Every process runs under --cap in a scope of its own. At most --jobs
scopes run at once (cap.sh's host-wide slots bound them too), granted
longest check first, by the seconds base's record says each took; each
check spreads over --width processes inside its scope (cgate's and
metamorphic's jobs, honki test's shards, the runners), so one slot does a
check's whole work. The fixed point's two builds run beside the rest.
"""
import argparse, contextlib, hashlib, heapq, itertools, json, os, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True  # no __pycache__ in the tree

LEVELS = ["-O0", "-O1", "-O2"]
BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}
CASE_LINE = re.compile(r"^(?:FAIL|KNOWN|UNSUPPORTED|REJECTED|FAILING|PASSES \(listed\)):? +(\S+?)(?::|\s|$)")
NAMES = re.compile(r"\b(claude|anthropic|co-authored-by|generated with)\b", re.I)
# A check's seconds when no record has its own: the order to start them in.
GUESS = {"fixed-point": 300, "honki": 400, "metamorphic": 300, "honki-test": 100, "honki-fuzz": 120,
         "cargo": 150, "runners": 120, "c-sanitize": 60, "c-jit": 40, "suite": 40}


_free = [0.0, 0.0]   # when slice_free last read the slice, and what


def slice_free():
    """GB honk.slice (cap.sh's scopes, everyone's) has left under its cap
    that the kernel cannot reclaim: its cap less its anonymous and shmem
    pages (tmpfs files a killed honkc left in /tmp stay charged to it).
    Read at most once a second."""
    if time.monotonic() - _free[0] < 1:
        return _free[1]
    _free[0], _free[1] = time.monotonic(), read_slice_free()
    return _free[1]


def read_slice_free():
    try:
        cg = subprocess.run(["systemctl", "--user", "show", "honk.slice", "-p", "ControlGroup", "--value"],
                            capture_output=True, text=True).stdout.strip()
        d = Path("/sys/fs/cgroup" + cg)
        cap = (d / "memory.max").read_text().strip()
        stat = dict(l.split() for l in (d / "memory.stat").read_text().splitlines())
        return (int(cap) - int(stat["anon"]) - int(stat["shmem"])) / 2 ** 30
    except (OSError, KeyError, ValueError):   # no slice, or no cap on it
        return float("inf")


class Slots:
    """At most n scopes at once whose expected peaks (GB) sum to at most
    gb, granted lowest priority value first: cap.sh's scopes share
    honk.slice, whose total cap OOM-kills a scope when they outgrow it."""

    def __init__(self, n, gb):
        self.n, self.gb, self.cv, self.queue, self.seq = n, gb, threading.Condition(), [], itertools.count()

    def acquire(self, prio, need):
        need = min(need, self.gb)
        with self.cv:
            me = (prio, next(self.seq))
            heapq.heappush(self.queue, me)
            while self.n == 0 or self.gb < need or self.queue[0] != me or slice_free() < need:
                self.cv.wait(2)
            heapq.heappop(self.queue)
            self.n -= 1
            self.gb -= need
            self.cv.notify_all()
        return need

    def release(self, need):
        with self.cv:
            self.n += 1
            self.gb += need
            self.cv.notify_all()


class Run:
    def __init__(self, a, root, honkc, side, slots, base_prio):
        self.a, self.root, self.honkc = a, Path(root), str(Path(honkc).resolve())
        # fuzz_gate.sh writes its program into honki/ while it builds, and
        # cargo's repo gates read every file there: one at a time per tree.
        self.tree_lock = threading.Lock()
        self.side, self.slots, self.base_prio = side, slots, base_prio
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
        self.res, self.lock, self.secs, self.local = {}, threading.Lock(), {}, threading.local()

    def sh(self, argv, mem="12G", secs=3600, env=None, cwd=None, tag=None, need=2):
        """Runs argv in a scope capped at mem once a slot and need GB (its
        expected peak, measured 2026-12-09) are free."""
        # Off the critical path (the fixed point; honki's build, test and
        # metamorphic chain), a check yields the CPU to it.
        if not getattr(self.local, "critical", False):
            argv = ["nice", "-n", "10", *argv]
        if self.a.cap:
            argv = [self.a.cap, mem, "timeout", str(secs), *argv]
        need = self.slots.acquire(getattr(self.local, "prio", 0), need)
        t0 = time.monotonic()
        try:
            p = subprocess.run([str(x) for x in argv], cwd=cwd or self.root, env=env or self.env,
                               stdin=subprocess.DEVNULL, capture_output=True)
        finally:
            self.slots.release(need)
            self.local.ran = getattr(self.local, "ran", 0) + time.monotonic() - t0
        if tag:
            say(f"{self.side} {tag} took {time.monotonic() - t0:.0f}s")
        return p

    def put(self, name, cases, count=None, note=""):
        cases = sorted({c.removeprefix("./") for c in cases})
        with self.lock:
            self.res[name] = {"fails": len(cases) if count is None else count, "cases": cases, "note": note}

    def text(self, p):
        return (p.stdout + p.stderr).decode(errors="replace")

    def cases(self, p):
        return {m.group(1) for l in self.text(p).splitlines() if (m := CASE_LINE.match(l))}

    # ---- checks ----
    def suite(self, b, lv):
        p = self.sh([self.honkc, "test", *BACKENDS[b], lv, "--stdlib", self.root / "stdlib"], secs=7200)
        t, cases = self.text(p), self.cases(p)
        m = re.search(r"honkc test --backend \w+: (\d+) passed, (\d+) failed, (\d+) unsupported, "
                      r"(\d+) rejected by the front end(?:; (\d+) other failure\(s\))?", t)
        if not m:
            cases.add(f"<no summary line, exit {p.returncode}>")
            return self.put(f"suite-{b}{lv}", cases)
        n = sum(int(x or 0) for x in m.groups()[1:])
        self.put(f"suite-{b}{lv}", cases, max(n, len(cases)), m.group(0))

    def program(self, name, path):
        p = self.sh([self.honkc, "run", "-O1", "--stdlib", self.root / "stdlib", path], need=1)
        t = self.text(p)
        cases = {l.split(":")[0] for l in t.splitlines() if l.endswith(": prints differently:") or " FAIL" in l}
        if p.returncode != 0 and not cases:
            cases = {f"{path} (exit {p.returncode})"}
        self.put(name, cases)

    def runners(self):
        p = self.sh(["python3", "-B", HERE / "par.py", "runners", "--honkc", self.honkc, "--root", self.root,
                     "--jobs", self.a.width, "--times", self.a.cache_dir / "runner-secs.json"], mem="16G", secs=3600, need=7)
        bad = {l[5:] for l in self.text(p).splitlines() if l.startswith("FAIL ")}
        self.put("runners", bad or ({f"<runners exit {p.returncode}>"} if p.returncode else set()))

    def cgate(self, mode, lv):
        out = Path(tempfile.mkdtemp(prefix=f"land-c{mode}"))
        p = self.sh(["python3", "-B", HERE / "cgate.py", "--honkc", self.honkc, "--root", self.root, "--mode", mode,
                     f"--level={lv}", "--out", out, "--jobs", self.a.width, "--cache", self.a.cgate_cache],
                    mem="16G", secs=14400, need=2.5)
        cases = self.cases(p)
        if p.returncode != 0 and not cases:
            cases = {f"<cgate exit {p.returncode}>"}
        shutil.rmtree(out, ignore_errors=True)
        self.put(f"c-{mode}{lv}", {c.replace(str(self.root) + "/", "") for c in cases})

    def fixed_point(self):
        d = Path(tempfile.mkdtemp(prefix="land-fp-"))
        prev, bins = self.honkc, []
        for i in (1, 2):
            o = d / f"s{i}"
            # (--trust=unverified: nothing builds verified yet, tools 7.1.
            # -O0, stages 6.3: what the default trust built while it only
            # kept optional passes from running. At -O1 unverified, honkc
            # writes an empty C file for honkc/main.honk and exits 0,
            # 2026-12-11.)
            argv = [prev, "build", "--trust=unverified", "-O0", "--stdlib", self.root / "stdlib", "honkc/main.honk", "-o", o]
            p = self.sh(argv, secs=1800, need=9, tag=f"fixed-point stage {i}")
            if p.returncode != 0:   # (killed for memory, say: honk.slice is shared) again at once, not after the rest
                say(f"{self.side} fixed-point stage {i} exit {p.returncode}; building it again:\n  "
                    + "\n  ".join(self.text(p).splitlines()[-8:]))
                p = self.sh(argv, secs=1800, need=9, tag=f"fixed-point stage {i} (again)")
            if p.returncode != 0:
                shutil.rmtree(d, ignore_errors=True)
                err = [l for l in self.text(p).splitlines() if "error" in l] or self.text(p).splitlines()[-1:]
                return self.put("fixed-point", {f"stage {i} build exit {p.returncode}: " + " | ".join(err[:3])})
            bins.append(o)
            prev = o
        same = bins[0].read_bytes() == bins[1].read_bytes()
        shutil.rmtree(d, ignore_errors=True)
        self.put("fixed-point", set() if same else {"stage 1 and stage 2 differ"})

    def honki_exe(self):
        """honki built by this honkc from this tree's honki/ and stdlib/, kept
        in <git common dir>/land/honki/<hash of the three>/ (a build is a
        function of them), so a change to neither builds it once; None if
        it does not build."""
        h = hashlib.sha256(Path(self.honkc).read_bytes())
        # The tracked files (fuzz_gate.sh writes a program into honki/ while
        # it runs); base's archive has no git and nothing else in it.
        top = subprocess.run(["git", "rev-parse", "--show-toplevel"], cwd=self.root, capture_output=True, text=True)
        p = subprocess.run(["git", "ls-files", "-z", "honki", "stdlib"], cwd=self.root, capture_output=True)
        mine = top.returncode == 0 and Path(top.stdout.strip()).resolve() == self.root.resolve()
        files = sorted(self.root / f for f in p.stdout.decode().split("\0") if f) if mine else \
            sorted(f for top in ("honki", "stdlib") for f in (self.root / top).rglob("*") if f.is_file())
        for f in files:
            if f.is_file():
                h.update(str(f.relative_to(self.root)).encode() + b"\0" + f.read_bytes() + b"\0")
        keep = self.a.cache_dir / "honki"
        exe = keep / h.hexdigest() / "honki"
        if exe.exists():
            os.utime(exe.parent)
            return exe
        tmp = Path(tempfile.mkdtemp(prefix="land-honki-")) / "honki"
        p = self.sh([self.honkc, "build", "--admit", "--trust=unverified", "-O0", "--stdlib", self.root / "stdlib",
                     "honki/driver/main.honk",
                     "-o", tmp], tag="honki build", need=5)
        if p.returncode != 0 or not tmp.exists():
            shutil.rmtree(tmp.parent, ignore_errors=True)
            return None
        exe.parent.mkdir(parents=True, exist_ok=True)
        part = exe.with_name(f"honki.{os.getpid()}.{threading.get_ident()}")
        shutil.copy2(tmp, part)
        os.replace(part, exe)
        shutil.rmtree(tmp.parent, ignore_errors=True)
        old = time.time() - 7 * 86400   # builds unused for a week go
        for d in keep.iterdir():
            if d.stat().st_mtime < old:
                shutil.rmtree(d, ignore_errors=True)
        return exe

    def honki(self):
        exe = self.honki_exe()
        if exe is None:
            for n in ("honki-test", "metamorphic"):
                self.put(n, {"honki does not build"})
            return
        prio = self.local.prio
        both = [threading.Thread(target=self.with_prio, args=(prio, f, exe)) for f in (self.honki_test, self.metamorphic)]
        for t in both:
            t.start()
        for t in both:
            t.join()

    def with_prio(self, prio, f, *args):
        self.local.prio, self.local.critical, self.local.ran = prio, True, 0
        f(*args)
        self.secs[f.__name__.replace("_", "-")] = round(self.local.ran)

    def honki_test(self, exe):
        # The cases split across width shards (honki test --shard k --shards n):
        # each prints its own FAILING lines and a summary of its share.
        n = self.a.width
        p = self.sh(["python3", "-B", HERE / "par.py", "shards", n, exe, "test", "--root", self.root, "--failing",
                     "--shard", "{k}", "--shards", "{n}"], mem=self.a.honki_mem, secs=14400, tag="honki test",
                    need=3)
        t = self.text(p).splitlines()
        sums = [list(map(int, re.findall(r"\d+", l))) for l in t if l.startswith("honki test: ")]
        note = (f"honki test: {sum(s[0] for s in sums)} passed, {sum(s[1] for s in sums)} known failures "
                f"({sum(s[2] for s in sums)} not defined yet), {sum(s[3] for s in sums)} unlisted failures, "
                f"{sum(s[4] for s in sums)} listed but passing") if len(sums) == n else \
            f"{len(sums)} of {n} shards gave a summary, exit {p.returncode}"
        cases = self.cases(p)
        if len(sums) != n:
            cases.add(f"<honki test: {n - len(sums)} shard(s) without a summary>")
        # honki's own cases (honki/tests/), named from the tree's root.
        p = self.sh([exe, "test", "--root", self.root / "honki", "--stdlib", self.root / "stdlib", "--failing"],
                    mem=self.a.honki_mem, secs=1800, tag="honki test --root honki", need=1)
        own = [l for l in self.text(p).splitlines() if l.startswith("honki test: ")]
        cases |= {"honki/" + c for c in self.cases(p)}
        if not own:
            cases.add(f"<honki test --root honki: no summary, exit {p.returncode}>")
        self.put("honki-test", cases, note=note + "; honki/tests: " + (own[0].removeprefix("honki test: ") if own else "-"))

    def metamorphic(self, exe):
        mm = self.root / "honki/tools/metamorphic.py"
        times = ["--times", self.a.cache_dir / "meta-secs.json"] if "--times" in mm.read_text() else []
        p = self.sh(["python3", mm, "--honki", exe, "--jobs", self.a.width] + times,
                    mem=self.a.honki_mem, secs=28800, env=dict(self.env, HONK_CAPPED="1"), tag="metamorphic",
                    need=4)
        self.put("metamorphic", {l.split(None, 2)[1] + " " + l.split(None, 2)[2].split()[0]
                                 for l in self.text(p).splitlines() if l.startswith("DIFF ") and len(l.split()) > 2})

    def fuzz(self):
        env = dict(self.env, HONKC=self.honkc, STDLIB=str(self.root / "stdlib"))
        with self.tree_lock:
            p = self.sh(["bash", self.root / "honki/tools/fuzz_gate.sh", "100000"], mem="16G", secs=7200, env=env, need=3.5)
        t = self.text(p).splitlines()
        bad = {l.split(":")[0] for l in t if re.search(r": FAIL\b", l)}
        self.put("honki-fuzz", bad or ({f"exit {p.returncode}"} if p.returncode else set()))

    def cargo(self):
        # cargo test's tests through nextest, which runs the test binaries at
        # once where cargo test runs them one after another, and its
        # doctests, which nextest does not run; either failing is `cargo test`.
        bad = set()
        for name, argv in (("cargo fmt", ["cargo", "fmt", "--all", "--", "--check"]),
                           ("cargo clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]),
                           ("cargo test", ["cargo", "nextest", "run", "--workspace", "--no-fail-fast"]),
                           ("cargo test", ["cargo", "test", "--workspace", "--doc"])):
            with self.tree_lock if argv[1] == "nextest" else contextlib.nullcontext():
                p = self.sh(argv, mem="16G", secs=7200, tag=" ".join(argv[:3]), need=4.5)
            if p.returncode != 0:
                bad.add(name)
                why = [l for l in self.text(p).splitlines() if re.search(r"FAIL|panicked|^error|rejected", l)]
                say(f"{self.side} {' '.join(argv[:3])} failed:\n  " + "\n  ".join(why[:20] or ["(no failure lines)"]))
        self.put("cargo", bad)


def say(s):
    print(f"land: {s}", flush=True)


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
                 # (a program of lowering without the C generator: it fails to build where
                 # a file lowering imports uses a name only the C generator's files have)
                 ("lower", lambda r: r.program("lower", "honkc/be/lower/global_scalar_test.honk")),
                 ("runners", lambda r: r.runners())]
        jobs += [(f"c-{m}-O0", lambda r, m=m: r.cgate(m, "-O0")) for m in ("sanitize", "jit")]
    if hk:
        jobs += [("honki", lambda r: r.honki()), ("honki-fuzz", lambda r: r.fuzz())]
    # cargo test's repo gates read docs/, tests/ and every .honk file, not
    # only crates/.
    if changed:
        jobs.append(("cargo", lambda r: r.cargo()))
    return jobs


def expected(name, rec):
    """The seconds a check is expected to take: base's record, else a guess."""
    secs = (rec or {}).get("_secs", {})
    return secs.get(name, GUESS.get(name, GUESS.get(re.sub(r"(-x64|-c|-ir)?-O\d$", "", name), 30)))


def run_jobs(r, jobs, rec):
    """Every job at once, each on a thread of its own; the slots order them."""
    def one(name, f):
        r.local.prio = r.base_prio - expected(name, rec)
        r.local.critical = name.split()[0] in ("fixed-point", "honki")
        r.local.ran = 0
        t0 = time.monotonic()
        try:
            f(r)
        except Exception as e:   # a check that cannot finish fails
            for n in cand_names([name.removesuffix(" (rerun)")]):
                r.put(n, {f"<land.py: {type(e).__name__}: {e}>"})
            raise
        finally:
            # The seconds its scopes ran (not waited for a slot) order the
            # next run; honki's are its build's and its longer half's.
            r.secs[name] = round(r.local.ran + (max(r.secs.get("honki-test", 0), r.secs.get("metamorphic", 0))
                                                if name == "honki" else 0))
        say(f"{r.side} {name} took {time.monotonic() - t0:.0f}s ({r.secs[name]}s running)")
    # Started longest first: a slot free at the start goes to whoever asks.
    ts = [threading.Thread(target=one, args=j)
          for j in sorted(jobs, key=lambda j: -expected(j[0], rec))]
    for t in ts:
        t.start()
        time.sleep(0.05)
    return ts


def main():
    t_start = time.monotonic()
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--base-honkc")
    ap.add_argument("--cap")
    ap.add_argument("--jobs", type=int, default=5, help="capped scopes at once")
    ap.add_argument("--width", type=int, default=12, help="processes inside each check's scope")
    ap.add_argument("--honki-mem", default="8G")
    ap.add_argument("--gb", type=float, default=18, help="GB the scopes' expected peaks may sum to")
    a = ap.parse_args()
    root = Path(git(Path.cwd(), "rev-parse", "--show-toplevel").strip())
    base = git(root, "rev-parse", a.base).strip()
    head = git(root, "rev-parse", "HEAD").strip()
    changed = [f for f in git(root, "diff", "--name-only", f"{base}...HEAD").splitlines() if f]
    jobs = plan(changed)
    names = [j[0] for j in jobs]
    say(f"{len(changed)} changed file(s) over {base[:9]}; checks: {', '.join(names) or 'none'}")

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
    a.cache_dir = rec_dir / "cache"
    a.cache_dir.mkdir(exist_ok=True)
    a.cgate_cache = a.cache_dir / "cgate"
    # A record is filed under its commit and its tree: base's results are its
    # tree's, so a merge or rebase that leaves a gated tree unchanged finds them.
    base_rec = rec_dir / f"{base}.json"
    base_tree = rec_dir / f"tree-{git(root, 'rev-parse', base + '^{tree}').strip()}.json"
    found = next((p for p in (base_rec, base_tree) if p.exists()), None)
    bres = json.loads(found.read_text()) if found else None
    # What honk.slice can hold now, less a GB of slack, bounds the estimates.
    free = slice_free()
    slots = Slots(a.jobs, min(a.gb, free - 1))
    if free - 1 < a.gb:
        say(f"honk.slice has {free:.1f} GB free: scopes' expected peaks capped at {free - 1:.1f} GB")
    cand = Run(a, root, a.honkc, "candidate", slots, 0)
    threads = run_jobs(cand, jobs, bres)
    tmp = None
    if bres is None or any(n not in bres for n in cand_names(names)):
        if not a.base_honkc:
            sys.exit(f"land: no record {base_rec} for base's checks; pass --base-honkc (a honkc built from base)")
        tmp = Path(tempfile.mkdtemp(prefix="land-base-"))
        subprocess.run(f"git archive {base} | tar -x -C {tmp}", shell=True, cwd=root, check=True)
        # After every candidate scope: the candidate's results come first.
        b = Run(a, tmp, a.base_honkc, "base", slots, 10 ** 7)
        threads += run_jobs(b, [j for j in jobs if j[0] != "fixed-point"], bres)
    for t in threads:
        t.join()
    # Every check has a result, or it fails.
    for side in [cand] + ([b] if tmp else []):
        for n in cand_names(names) + ["fixed-point"] * ("fixed-point" in names and side is cand):
            if n not in side.res:
                side.put(n, {"<land.py: no result>"})
    if tmp:
        bres = dict(bres or {}, **b.res)
        base_rec.write_text(json.dumps(bres, indent=1))
        base_tree.write_text(json.dumps(bres, indent=1))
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
    # The fixed point reruns only when a build did not finish (killed for
    # memory, timed out); its two stages differing is never load.
    for n in sorted(cand.res):
        if regressed(n)[0] and not (n == "fixed-point" and "differ" in "".join(cand.res[n]["cases"])):
            job = "honki" if n in ("honki-test", "metamorphic") else n
            if job in by_name:
                for t in run_jobs(cand, [(f"{job} (rerun)", by_name[job])], bres):
                    t.join()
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
    secs = dict((bres or {}).get("_secs", {}), **{k: v for k, v in cand.secs.items() if not k.endswith("(rerun)")})
    rec = json.dumps(dict(bres or {}, **cand.res, _secs=secs), indent=1)
    (rec_dir / f"{head}.json").write_text(rec)
    (rec_dir / f"tree-{git(root, 'rev-parse', 'HEAD^{tree}').strip()}.json").write_text(rec)
    say(f"took {time.monotonic() - t_start:.0f}s")
    print("land: yes, monotonic" if not worse else "land: NO")
    return 1 if worse else 0


def cand_names(names):
    out = []
    for n in names:
        out += ["honki-test", "metamorphic"] if n == "honki" else [] if n == "fixed-point" else [n]
    return out


if __name__ == "__main__":
    sys.exit(main())
