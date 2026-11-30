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
            and -O2, counted by case from honkc test's summary line: every
            expect "ok" case that failed (a KNOWN, baseline-excused, one
            included), that the front end rejected, that is unsupported, or
            that the runner did not run; on c also every other failure (a
            rejection or tool case's, a suite rule's, a baseline entry's). A
            case that fails two ways counts once
  opt, isel, ra  be/opt's goldens, be/x64's isel test, be/ra's tests
  runners   every honkc/**/testdata/*/run.py: one not listed in RUNNERS
            below with its invocation fails as "not gated"
  caps      every honkc .honk file at most 750 lines
  repo      cargo fmt --check, cargo clippy -D warnings, cargo test --workspace
            (repo_gates included)
  branches  every worktree whose head has commits not on origin/main, or
            that has uncommitted changes: unlanded work
  honki-test   honki (built by honkc --admit) `test --failing` over the
            acceptance suite: every error of `honkc check` on honki (an
            obligation honkc cannot prove), every case it does not pass,
            every listed case that passes, and every tests/baseline/honki.txt
            entry counts
  honki-fuzz   honki/tools/fuzz_gate.sh: every demand's fuzz evidence on
            100000 samples; each fuzzer FAIL counts
  metamorphic  honki/tools/metamorphic.py: every verdict a rewrite changes,
            and every tests/baseline/metamorphic.txt entry, counts
  c-sanitize-<level>  each runnable expect "ok" case's C (`honkc build
            <level> -o x.c`) and the runtime under the strict C99 flags plus
            -fsanitize=address,undefined, run against its oracle (cgate.py)
  c-jit-<level>  the same C run in process through libtcc (cgate.py)
"""
import argparse, concurrent.futures, os, re, shutil, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE = ROOT / "honkc" / "gate"
LEVELS = ["-O0", "-O1", "-O2"]
BACKENDS = {"c": [], "x64": ["--backend", "x64"], "ir": ["--backend", "ir"]}
# Each gated testdata runner: the argv lists it runs with after
# `python3 <run.py>`, one run per list, with {honkc}, {out} (a fresh
# directory per run), {root} (the repository) and {honkfmt} (honkfmt, built
# by the gate with honkc) substituted. A runner that compares against a
# "baseline" compiler gets honkc itself: the gate has no other compiler.
# A runner missing here fails the gate.
RUNNERS = {
    "honkc/bce/testdata/format_capacity/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/bce/testdata/overflow/run.py": [
        ["--honkc", "{honkc}"],
        ["--honkc", "{honkc}", "--x64"],
    ],
    "honkc/bce/testdata/signed_division/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/be/testdata/a64/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/checked_reduction_width/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/conditional_reduction/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/be/testdata/float_wrap/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/be/testdata/lane_forward/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_float/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_forward/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_span/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/pool_null/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/vector_m2r/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/cg/testdata/evaluation_order/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/cg/testdata/value_semantics/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/driver/testdata/dstack_alloc/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/driver/testdata/fix_evidence/run.py": [
        ["--honkc", "{honkc}", "--honkfmt", "{honkfmt}"],
    ],
    "honkc/front/testdata/loader_current_dir/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/front/testdata/source_spans/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/aggregate_pack/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/opt/testdata/global_scalars/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/opt/testdata/metadata_reuse/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/opportunities/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_null/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_query/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_read_query/run.py": [
        ["--compiler", "{honkc}", "--baseline", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_store/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/saved_relative_null/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--native"],
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/stride_reuse/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--validation"],
    ],
    "honkc/proof/testdata/enum_discharge/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/tc/testdata/block_function_lends/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/call_tyargs/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/callee_empty_joins/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/callee_empty_slots/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/captured_parameter_lends/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/const_append/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/constant_types/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/default_field_identity/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/default_type_arguments/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/effect_defaults/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/exclusive_escape/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/exclusive_lends/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/global_extents/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/handler_lifetime/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/tc/testdata/holder_reset/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/init_order_constants/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/local_type_scopes/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/method_receivers/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/mixed_string_branches/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/nominal_defaults/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/nominal_lexical/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/optional_branch_context/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/owned_parameter_moves/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/owner_relay/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/scalar_ref_holders/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/self_array_holders/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/whole_array_borrow/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
}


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
        p = self.run(["python3", "-B", GATE / name, *extra])
        out = p.stdout.decode(errors="replace").splitlines()
        fails = sum(1 for l in out if l.startswith("FAIL"))
        if p.returncode != 0 and fails == 0:
            fails = 1
        self.record(item, fails, [l for l in out if l.startswith("FAIL")] or out[-3:] if fails else ())

    def honkc_args(self):
        return ["--honkc", self.a.honkc, "--stdlib", ROOT / "stdlib"] + (["--cap", self.a.cap] if self.a.cap else [])

    def suite(self, backend, level):
        # Every backend prints `honkc test --backend <b>: P passed, F failed,
        # U unsupported, R rejected by the front end` over the expect "ok"
        # cases; the C backend adds `; O other failure(s)` (a rejection or
        # tool case, a suite rule, the run itself). Failed, unsupported,
        # rejected, other, and every expect "ok" case not among them count.
        p = self.run([self.a.honkc, "test", *BACKENDS[backend], level, "--stdlib", ROOT / "stdlib"], secs=7200)
        out = p.stdout.decode(errors="replace")
        err = p.stderr.decode(errors="replace").splitlines()
        detail = [l for l in err if l.startswith(("FAIL", "KNOWN"))]
        # The summary line: c's follows `honkc test: ...; ` on its line.
        m = re.search(r"(?m)^(?:honkc test: [^\n]*?; )?honkc test --backend (\w+): (\d+) passed, (\d+) failed, "
                      r"(\d+) unsupported, (\d+) rejected by the front end(?:; (\d+) other failure\(s\))?$", out)
        if not m or m.group(1) != backend or (backend == "c") != (m.group(6) is not None):
            self.record(f"suite-{backend}{level}", 1, ["no summary line: " + out[-200:]] + detail)
            return
        passed, failed, unsup, front = map(int, m.groups()[1:5])
        other = int(m.group(6) or 0)
        unrun = ok_cases() - (passed + failed + unsup + front)
        fails = failed + unsup + front + other + max(unrun, 0)
        if p.returncode != 0 and fails == 0:
            fails = 1
            detail.append(f"exit {p.returncode} with no failure counted")
        counts = [f"{passed} passed, {failed} failed, {unsup} unsupported, {front} rejected by the front end, "
                  f"{unrun} expect-ok cases not run" + (f", {other} other failure(s)" if backend == "c" else "")]
        detail = counts + detail
        self.record(f"suite-{backend}{level}", fails, detail)

    def program(self, item, path, ok_rc=0):
        p = self.run([self.a.honkc, "run", "-O1", "--stdlib", ROOT / "stdlib", path])
        tail = (p.stdout + p.stderr).decode(errors="replace").strip().splitlines()[-3:]
        self.record(item, 0 if p.returncode == ok_rc else 1, tail if p.returncode != ok_rc else ())

    def runners(self):
        found = sorted(ROOT.glob("honkc/**/testdata/*/run.py"))
        fails, detail = 0, []
        work = ROOT / "target" / "gate"
        honkfmt = work / "honkfmt"
        work.mkdir(parents=True, exist_ok=True)
        p = self.run([self.a.honkc, "build", "--stdlib", ROOT / "stdlib", "honkfmt/main.honk", "-o", honkfmt])
        if p.returncode != 0:
            fails += 1
            detail.append(f"honkfmt does not build: {(p.stdout + p.stderr).decode(errors='replace').strip()[-160:]}")
        jobs = []
        for r in found:
            rel = str(r.relative_to(ROOT))
            if rel not in RUNNERS:
                fails += 1
                detail.append(f"not gated: {rel}")
                continue
            for k, argv in enumerate(RUNNERS[rel]):
                out = work / f"{rel.replace('/', '_')}.{k}"
                shutil.rmtree(out, ignore_errors=True)
                argv = [x.format(honkc=self.a.honkc, out=out, root=ROOT, honkfmt=honkfmt) for x in argv]
                jobs.append((rel, r, argv))
        # The runners are independent: several at once (cap.sh bounds them).
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            done = list(pool.map(lambda j: self.run(["python3", j[1], *j[2]]), jobs))
        for (rel, _, argv), p in zip(jobs, done):
            if p.returncode != 0:
                fails += 1
                detail.append(f"failed: {rel} {' '.join(argv[2:])}: "
                              f"{(p.stdout + p.stderr).decode(errors='replace').strip()[-160:]}")
        for rel in sorted(set(RUNNERS) - {str(r.relative_to(ROOT)) for r in found}):
            fails += 1
            detail.append(f"listed but missing: {rel}")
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


    def honki(self):
        """honki built by the gate's honkc: (path or None, the errors of its
        check without --admit). Each obligation honkc cannot prove in honki
        is a failure; honki is then built with --admit (the obligations as
        runtime checks, tools 7.1) so that its suite run still happens."""
        if getattr(self, "_honki", None):
            return self._honki
        work = ROOT / "target" / "gate"
        work.mkdir(parents=True, exist_ok=True)
        exe = work / "honki"
        p = self.run([self.a.honkc, "check", "--stdlib", ROOT / "stdlib", "honki/driver/main.honk"])
        text = (p.stdout + p.stderr).decode(errors="replace").splitlines()
        unproven = [l.replace(str(ROOT) + "/", "") for l in text if ": error: " in l]
        if p.returncode != 0 and not unproven:
            unproven = [f"honkc check of honki: exit {p.returncode}: " + " | ".join(text[-3:])]
        p = self.run([self.a.honkc, "build", "--admit", "--stdlib", ROOT / "stdlib", "honki/driver/main.honk",
                      "-o", exe])
        if p.returncode != 0:
            unproven.append(f"honki does not build with --admit: "
                            f"{(p.stdout + p.stderr).decode(errors='replace').strip()[-300:]}")
            exe = None
        self._honki = (exe, unproven)
        return self._honki

    def honki_test(self):
        exe, unproven = self.honki()
        if exe is None:
            self.record("honki-test", len(unproven), unproven)
            return
        p = self.run([exe, "test", "--root", ROOT, "--failing"], mem=self.a.honki_mem, secs=14400)
        out = p.stdout.decode(errors="replace").splitlines()
        bad = {}
        for l in out:
            for pre in ("FAILING: ", "FAIL: ", "PASSES (listed): "):
                if l.startswith(pre):
                    bad.setdefault(l[len(pre):].split(" ", 1)[0], l)
        # A baseline entry is a failure whatever honki made of its case.
        for l in (ROOT / "tests/baseline/honki.txt").read_text().splitlines():
            if l.strip() and not l.lstrip().startswith("#"):
                case = l.split()[-1]
                bad[case] = bad.get(case, "not judged") + " [listed in tests/baseline/honki.txt]"
        detail = [f"honki unproven: {u}" for u in unproven] + [f"{c}: {why}" for c, why in sorted(bad.items())]
        summary = [l for l in out if l.startswith("honki test: ")]
        fails = len(bad) + len(unproven)
        if not summary:
            fails += 1
            detail.insert(0, f"no summary line (exit {p.returncode}): "
                          + (p.stdout + p.stderr).decode(errors="replace").strip()[-300:])
        else:
            detail.insert(0, summary[-1])
            if p.returncode != 0 and not bad:
                fails += 1
        self.record("honki-test", fails, detail)

    def honki_fuzz(self):
        env = dict(self.env, HONKC=str(Path(self.a.honkc).resolve()), STDLIB=str(ROOT / "stdlib"))
        argv = ["bash", ROOT / "honki/tools/fuzz_gate.sh", "100000"]
        if self.a.cap:
            argv = [self.a.cap, "16G", "timeout", "7200", *argv]
        p = subprocess.run([str(x) for x in argv], cwd=ROOT, env=env, stdin=subprocess.DEVNULL, capture_output=True)
        text = (p.stdout + p.stderr).decode(errors="replace").splitlines()
        bad = [l for l in text if re.search(r": FAIL\b", l)]
        fails = len(bad) + (1 if p.returncode != 0 and not bad else 0)
        detail = bad if bad else ([f"exit {p.returncode}: " + " | ".join(text[-5:])] if fails else [])
        self.record("honki-fuzz", fails, detail)

    def metamorphic(self):
        exe, unproven = self.honki()
        if exe is None:
            self.record("metamorphic", 1, unproven[-1:])
            return
        env = dict(self.env, HONK_CAPPED="1")
        argv = ["python3", ROOT / "honki/tools/metamorphic.py", "--honki", exe, "--jobs", "6"]
        if self.a.cap:
            argv = [self.a.cap, self.a.honki_mem, "timeout", "28800", *argv]
        p = subprocess.run([str(x) for x in argv], cwd=ROOT, env=env, stdin=subprocess.DEVNULL, capture_output=True)
        out = p.stdout.decode(errors="replace").splitlines()
        diffs = [l for l in out if l.startswith("DIFF ")]
        listed = [l.strip() for l in (ROOT / "tests/baseline/metamorphic.txt").read_text().splitlines()
                  if l.strip() and not l.startswith("#")]
        summary = [l for l in out if re.match(r"\d+ cases; ", l)]
        fails = len(diffs) + len(listed)
        detail = (summary[-1:] + diffs + [f"listed in tests/baseline/metamorphic.txt: {l}" for l in listed])
        if not summary:
            fails += 1
            detail.insert(0, f"no summary line (exit {p.returncode}): "
                          + (p.stdout + p.stderr).decode(errors="replace").strip()[-300:])
        elif p.returncode != 0 and fails == 0:
            fails = 1
        self.record("metamorphic", fails, detail)

    def cgate(self, mode, level):
        item = f"c-{mode}{level}"
        p = self.run(["python3", GATE / "cgate.py", "--honkc", self.a.honkc, "--root", ROOT, "--mode", mode,
                      f"--level={level}", "--out", ROOT / "target" / "gate" / item], mem="16G", secs=14400)
        out = p.stdout.decode(errors="replace").splitlines()
        bad = [l for l in out if l.startswith("FAIL")]
        fails = len(bad) + (1 if p.returncode != 0 and not bad else 0)
        detail = [l for l in out if l.startswith("cgate: ")] + bad
        if fails and not bad:
            detail.append(f"exit {p.returncode}: " + (p.stdout + p.stderr).decode(errors="replace").strip()[-300:])
        self.record(item, fails, detail)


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
    ap.add_argument("--honki-mem", default="8G", help="the memory cap of honki's runs")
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
              ("runners", g.runners), ("caps", g.caps), ("repo", g.repo), ("branches", g.branches),
              ("honki-test", g.honki_test), ("honki-fuzz", g.honki_fuzz), ("metamorphic", g.metamorphic)]
    for mode in ("sanitize", "jit"):
        for lv in LEVELS:
            items.append((f"c-{mode}{lv}", lambda mode=mode, lv=lv: g.cgate(mode, lv)))
    only = set(a.only.split(",")) if a.only else None
    for name, fn in items:
        if only is None or name in only or any(name.startswith(o) for o in only):
            t0 = time.monotonic()
            fn()
            print(f"    time: {name} {time.monotonic() - t0:.0f}s", flush=True)
    total = sum(f for _, f in g.results)
    print(f"gate: {len(g.results)} items, {sum(1 for _, f in g.results if f)} failing, {total} failure(s)")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
