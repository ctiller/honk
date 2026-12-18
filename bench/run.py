#!/usr/bin/env python3
"""Honk's port of the Goose benchmark suite, against Goose, C++ and Rust.

Builds every implementation of each benchmark on this machine, runs each one
with stdin from /dev/null, and records whole-process wall time (best of
--reps runs after --warmups discarded runs) and peak RSS. Every row of one
benchmark at one size must print the same checksum lines; a row that does
not is marked BAD and left out of every comparison.

  Goose   the Goose compiler's C (`goose -O2 --standalone -o f.c`, as
          Goose's own bench/run_bench.py does) built by gcc and by clang
          with -O2 -DGS_STACK_RESERVE=2147483648ull -pthread -lm -ldl;
  C++     bench/cpp/<file> with -O2 -std=c++20 -DBENCH_N=n -DVARIANT=v
          -pthread -lm -ldl, by g++ and by clang++;
  Rust    rustc -O -C codegen-units=1, when Goose's bench/rust exists;
  Honk    bench/honk/<file>.honk through honkc, all --trust=unverified
          (nothing builds verified yet): `honkc build -O0` (the C
          path) as honk-c; `honkc build --backend x64 -o <exe>` at build's
          default level (-O1, proven facts) as honk-x64, at
          -O2 (facts of any evidence) as honk-x64-all, and at -O2 with
          --admit as honk-x64-admit.

Builds run in parallel, each under build/cap.sh; the timed runs run one at a
time, each in its own memory-capped systemd scope in honk.slice (as
honkc/be/testdata/bench/run.sh does with BENCH_RUNCAP), through bench/timeit
so that the scope's setup is not timed. Goose and C++/Rust sizes are baked in
as Goose's harness does: the `// BENCH_N` line is rewritten in a copy of a
Goose, Rust or Honk source, and C++ takes -DBENCH_N.

  bench/run.py                         # large size, everything
  bench/run.py --only sum,tree --sizes small --reps 1
  bench/run.py --report-only           # rewrite the report from saved results

The report goes to --report (default target/bench/results.md); the
measurements are kept in <gen>/results.json and merged across runs.
"""

import argparse
import concurrent.futures as cf
import json
import math
import os
import re
import shutil
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
# Goose: a checkout of github.com/aardappel/goose (--goose, or $GOOSE_HOME) with its compiler built
# at build/goose (or $GOOSE_EXE).
GOOSE_HOME = os.environ.get("GOOSE_HOME")
GOOSE_BENCH = Path(GOOSE_HOME or "/home/craig/duck-hold/goose") / "bench"
GOOSE_EXE = Path(os.environ.get("GOOSE_EXE") or (Path(GOOSE_HOME) / "build" / "goose" if GOOSE_HOME
                                                 else "/home/craig/duck-hold/target/goose-build/goose"))
CAP = REPO / "build" / "cap.sh"   # used where it exists
STOP = os.environ.get("HONK_BENCH_STOP")   # a file whose existence halts the timed runs
SIZE_NAMES = ["small", "medium", "large"]
STACK_RESERVE = "GS_STACK_RESERVE=2147483648ull"
C_LINK = ["-pthread", "-lm", "-ldl"]

# clang as Goose's harness finds it: the versioned name where there is one.
CLANG = "clang-20" if shutil.which("clang-20") else "clang"
CLANGXX = "clang++-20" if shutil.which("clang++-20") else "clang++"

HONK_CFGS = {
    "honk-c": dict(kind="c"),
    "honk-x64": dict(kind="x64", level=[], admit=False),
    "honk-x64-all": dict(kind="x64", level=["-O2"], admit=False),
    "honk-x64-admit": dict(kind="x64", level=["-O2"], admit=True),
}


def B(name, sizes, goose, cpp, rust, honk, param="N"):
    return dict(name=name, sizes=sizes, goose=goose, param=param,
                cpp=[dict(label=l, file=f, variant=v, tier=t) for l, f, v, t in cpp],
                rust=rust, honk=honk)


# Goose's manifest (bench/run_bench.py), with each benchmark's Honk ports.
# goose/rust/honk: (label, file). cpp: (label, file, VARIANT, tier).
BENCHMARKS = [
    B("sum", [1000000, 16000000, 128000000],
      [("goose grow-only array", "sum.goose")],
      [("cpp vector", "sum.cpp", 0, "idiomatic"),
       ("cpp vector+reserve", "sum.cpp", 1, "expert")],
      [("rust Vec, collect", "sum.rs")],
      [("honk grow-only array", "sum.honk")]),
    B("push", [1000000, 16000000, 64000000],
      [("goose array, typed references", "push.goose")],
      [("cpp vector, indices", "push.cpp", 0, "idiomatic"),
       ("cpp vector+reserve, indices", "push.cpp", 1, "expert"),
       ("cpp deque, pointers", "push.cpp", 2, "idiomatic")],
      [("rust Vec+reserve, indices", "push.rs")],
      [("honk array, references", "push.honk")]),
    B("strlist", [200000, 2000000, 8000000],
      [("goose inline strings, owned", "strlist.goose")],
      [("cpp vector<string>", "strlist.cpp", 0, "idiomatic"),
       ("cpp vector<string_view>", "strlist.cpp", 1, "expert"),
       ("cpp flat offsets", "strlist.cpp", 2, "expert")],
      [("rust Vec<String>", "strlist_owned.rs"), ("rust Vec<&str>", "strlist_borrowed.rs")],
      [("honk inline strings, owned", "strlist.honk")]),
    B("records", [500000, 4000000, 16000000],
      [("goose variable enum", "records_var.goose"), ("goose fixed enum", "records_fixed.goose")],
      [("cpp virtual + unique_ptr", "records.cpp", 0, "idiomatic"),
       ("cpp variant + string", "records.cpp", 1, "idiomatic"),
       ("cpp variant + buffer", "records.cpp", 2, "expert")],
      [("rust enum + String", "records.rs")],
      [("honk variable enum", "records_var.honk"), ("honk fixed enum", "records_fixed.honk")]),
    B("tree", [16, 20, 24],
      [("goose pool + typed relative refs", "tree.goose")],
      [("cpp unique_ptr", "tree.cpp", 0, "idiomatic"),
       ("cpp new/delete", "tree.cpp", 1, "idiomatic"),
       ("cpp arena + indices", "tree.cpp", 2, "expert")],
      [("rust Box nodes", "tree_box.rs"), ("rust arena + indices", "tree_arena.rs")],
      [("honk pool + relative refs", "tree.honk")], param="depth"),
    B("interp", [16, 20, 24],
      [("goose case functions + relative refs", "interp.goose")],
      [("cpp virtual + unique_ptr", "interp.cpp", 0, "idiomatic"),
       ("cpp variant + arena", "interp.cpp", 1, "expert"),
       ("cpp tagged union + arena", "interp.cpp", 2, "expert")],
      [("rust enum + Box", "interp_box.rs"), ("rust enum + arena indices", "interp_arena.rs")],
      [("honk case functions + relative refs", "interp.honk")], param="depth"),
    B("graph", [100000, 500000, 2000000],
      [("goose one-pass, typed relative refs", "graph.goose"),
       ("goose CSR two-pass", "graph_csr.goose")],
      [("cpp vector<vector>", "graph.cpp", 0, "idiomatic"),
       ("cpp CSR two-pass", "graph.cpp", 1, "expert"),
       ("cpp arena + indices", "graph.cpp", 2, "expert")],
      [("rust Vec<Vec>", "graph_nested.rs"), ("rust CSR two-pass", "graph_csr.rs"),
       ("rust arena + indices", "graph_arena.rs")],
      [("honk one-pass, relative refs", "graph.honk"), ("honk CSR two-pass", "graph_csr.honk")],
      param="V"),
    B("words", [500000, 4000000, 16000000],
      [("goose slices + open addressing", "words.goose"),
       ("goose std dictionary", "words_dictionary.goose")],
      [("cpp unordered_map<string>", "words.cpp", 0, "idiomatic"),
       ("cpp unordered_map<string_view>", "words.cpp", 1, "idiomatic"),
       ("cpp open addressing", "words.cpp", 2, "expert")],
      [("rust HashMap<&str>", "words_hashmap.rs"), ("rust open addressing", "words_open.rs")],
      [("honk slices + open addressing", "words.honk"),
       ("honk std dictionary", "words_dictionary.honk")]),
    B("particles", [100000, 1000000, 4000000],
      [("goose AoS, elementwise", "particles.goose"),
       ("goose AoS, per component", "particles_scalar.goose")],
      [("cpp AoS, per component", "particles.cpp", 0, "expert"),
       ("cpp AoS, elementwise", "particles.cpp", 2, "idiomatic"),
       ("cpp SoA", "particles.cpp", 1, "expert")],
      [("rust AoS, elementwise", "particles.rs"),
       ("rust AoS, per component", "particles_scalar.rs")],
      [("honk AoS, elementwise", "particles.honk"),
       ("honk AoS, per component", "particles_scalar.honk")]),
    B("sexp", [20000, 100000, 300000],
      [("goose pool + refs, inline text", "sexp.goose")],
      [("cpp unique_ptr + string", "sexp.cpp", 0, "idiomatic"),
       ("cpp arena + string_view", "sexp.cpp", 1, "expert")],
      [("rust enum + Box + String", "sexp_box.rs"), ("rust arena + &str", "sexp_arena.rs")],
      [("honk pool + refs, inline text", "sexp.honk")]),
    B("lru", [2000000, 8000000, 32000000],
      [("goose reusable pool + pool-relative refs", "lru.goose")],
      [("cpp list + unordered_map", "lru.cpp", 0, "idiomatic"),
       ("cpp arena + open addressing", "lru.cpp", 1, "expert")],
      [("rust HashMap + arena", "lru_hashmap.rs"),
       ("rust open addressing + arena", "lru_open.rs")],
      [("honk pool + relative refs", "lru.honk")]),
    B("scene", [12, 14, 16],
      [("goose pool + inline child refs", "scene.goose")],
      [("cpp unique_ptr children", "scene.cpp", 0, "idiomatic"),
       ("cpp arena + child indices", "scene.cpp", 1, "expert")],
      [("rust Box children", "scene_box.rs"), ("rust arena + child indices", "scene_arena.rs")],
      [("honk pool + inline child refs", "scene.honk")], param="depth"),
    B("calc", [100000, 400000, 1600000],
      [("goose local pool + return from", "calc.goose")],
      [("cpp unique_ptr + exceptions", "calc.cpp", 0, "idiomatic"),
       ("cpp arena + error codes", "calc.cpp", 1, "expert")],
      [("rust Box + Result", "calc_box.rs"), ("rust arena + Result", "calc_arena.rs")],
      [("honk local pool + return from", "calc.honk")]),
    B("bintrees", [15, 17, 19],
      [("goose local pool per tree", "bintrees.goose")],
      [("cpp new/delete", "bintrees.cpp", 0, "idiomatic"),
       ("cpp vector arena", "bintrees.cpp", 1, "expert")],
      [("rust Box", "bintrees_box.rs"), ("rust Vec arena", "bintrees_arena.rs")],
      [("honk local pool per tree", "bintrees.honk")], param="depth"),
    B("respond", [100000, 400000, 1600000],
      [("goose inline DTO", "respond.goose"), ("goose streaming", "respond_stream.goose")],
      [("cpp DTO + string", "respond.cpp", 0, "idiomatic"),
       ("cpp streaming", "respond.cpp", 1, "expert")],
      [("rust DTO + String", "respond_dto.rs"), ("rust streaming", "respond_stream.rs")],
      [("honk inline DTO", "respond.honk"), ("honk streaming", "respond_stream.honk")]),
    B("blur", [1024, 2048, 8192],
      [("goose flat indexing", "blur.goose"), ("goose row slices", "blur_rows.goose")],
      [("cpp flat indexing", "blur.cpp", 0, "idiomatic"),
       ("cpp row pointers", "blur.cpp", 1, "expert")],
      [("rust flat indexing", "blur_index.rs"), ("rust row slices", "blur_windows.rs")],
      [("honk flat indexing", "blur.honk"), ("honk row slices", "blur_rows.honk")], param="W"),
]

GOOSE_N = r"^(\s*let\s+\w+\s*=\s*)(\d+)(\s*;.*//\s*BENCH_N.*)$"
RUST_N = r"^(\s*const\s+\w+\s*:\s*\w+\s*=\s*)(\d+)(\s*;.*//\s*BENCH_N.*)$"
HONK_N = r"^(\s*let\s+\w+(?:\s*:\s*\w+)?\s*=\s*)(\d+)(\s*;.*//\s*BENCH_N.*)$"


def write_sized(src, dst, n, pattern):
    """A copy of src with the number on its `// BENCH_N` line replaced."""
    out, hit = [], False
    for line in Path(src).read_text().split("\n"):
        m = None if hit else re.match(pattern, line)
        if m:
            hit = True
            line = f"{m.group(1)}{n}{m.group(3)}"
        out.append(line)
    if not hit:
        raise SystemExit(f"no '// BENCH_N' line in {src}")
    Path(dst).write_text("\n".join(out))


def run_log(argv, log, env=None, cap="8G", timeout=1800):
    """Run a build step under build/cap.sh, its output in log."""
    capped = [str(CAP), cap] if CAP.exists() else []
    with open(log, "wb") as f:
        r = subprocess.run(capped + ["timeout", str(timeout)] + [str(a) for a in argv],
                           stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT,
                           env=env, cwd=REPO)
    return r.returncode == 0


def slug(s):
    return re.sub(r"[^A-Za-z0-9]+", "_", s).strip("_")


class Harness:
    def __init__(self, args):
        self.a = args
        self.gen = Path(args.gen).resolve()
        self.honkc = Path(args.honkc).resolve()
        self.timeit = self.gen / "timeit"

    # --- builds: each returns (exe or None, note) ---------------------------

    def goose_c(self, b, file, sname, n):
        base = self.gen / f"{b}_{sname}_{Path(file).stem}"
        src = base.with_suffix(".goose")
        write_sized(GOOSE_BENCH / "goose" / file, src, n, GOOSE_N)
        cfile = base.with_suffix(".c")
        ok = run_log([GOOSE_EXE, "-O2", "--standalone", "-o", cfile, src],
                     base.with_suffix(".goose.log"),
                     env=dict(os.environ, GOOSE_STDLIB=str(GOOSE_BENCH.parent / "stdlib")))
        return cfile if ok else None

    def build_goose(self, cfile, cc, exe):
        if cfile is None:
            return None, "goose compile failed"
        ok = run_log([cc, "-O2", f"-D{STACK_RESERVE}", cfile, "-o", exe] + C_LINK,
                     f"{exe}.log")
        return (exe, None) if ok else (None, f"{cc} failed")

    def build_cpp(self, file, variant, n, cxx, exe):
        ok = run_log([cxx, "-O2", "-std=c++20", f"-DBENCH_N={n}", f"-DVARIANT={variant}",
                      GOOSE_BENCH / "cpp" / file, "-o", exe] + C_LINK, f"{exe}.log")
        return (exe, None) if ok else (None, f"{cxx} failed")

    def build_rust(self, file, n, exe):
        src = Path(f"{exe}.rs")
        write_sized(GOOSE_BENCH / "rust" / file, src, n, RUST_N)
        ok = run_log(["rustc", "-O", "-C", "codegen-units=1", "-o", exe, src], f"{exe}.log")
        return (exe, None) if ok else (None, "rustc failed")

    def build_honk(self, file, n, cfg, exe):
        src = Path(f"{exe}.honk")
        write_sized(HERE / "honk" / file, src, n, HONK_N)
        c = HONK_CFGS[cfg]
        log = f"{exe}.log"
        if c["kind"] == "c":
            ok = run_log([self.honkc, "build", "--trust=unverified", "-O0", src, "-o", exe], log, cap="10G")
            return (exe, None) if ok else (None, "honkc build failed")
        # What `honkc build --trust=unverified --backend x64` makes
        # (nothing builds verified yet, tools §7.1), at -O1 unless the row
        # names a level.
        argv = [self.honkc, "build", "--trust=unverified", "--backend", "x64"] + c["level"] + (["--admit"] if c["admit"] else [])
        ok = run_log(argv + [src, "-o", exe], log, cap="10G")
        return (exe, None) if ok and Path(exe).exists() else (None, "honkc x64 build failed")

    # --- timing --------------------------------------------------------------

    def run_once(self, exe):
        if STOP and Path(STOP).exists():
            sys.exit(f"halted: {STOP} exists")
        rep = Path(f"{exe}.t")
        rep.unlink(missing_ok=True)
        with open(f"{exe}.out", "wb") as fo, open(f"{exe}.err", "wb") as fe:
            subprocess.run(["systemd-run", "--user", "--scope", "-q", "--slice=honk.slice",
                            "-p", f"MemoryMax={self.a.runcap}", "-p", "MemorySwapMax=0",
                            str(self.timeit), str(rep), str(self.a.timeout), str(exe)],
                           stdin=subprocess.DEVNULL, stdout=fo, stderr=fe)
        try:
            ns, kb, code = rep.read_text().split()
        except (OSError, ValueError):
            return None, 0, -1, ""
        out = Path(f"{exe}.out").read_text(errors="replace").strip()
        return int(ns) / 1e6, int(kb) * 1024, int(code), out

    def measure(self, exe):
        """Best time and largest peak over --reps runs after --warmups runs. A
        first run slower than --slow seconds is the measurement on its own."""
        runs = []
        for k in range(self.a.warmups + self.a.reps):
            ms, pk, code, out = self.run_once(exe)
            if code != 0:
                note = "timeout" if code == 124 else f"exit {code}"
                return dict(ok=False, note=note)
            runs.append((ms, pk, out))
            if k == 0 and ms > self.a.slow * 1000:
                return dict(ok=True, ms=ms, peak=pk, out=out, single=True)
        timed = runs[self.a.warmups:]
        return dict(ok=True, ms=min(r[0] for r in timed), peak=max(r[1] for r in timed),
                    out=timed[-1][2])


def rows_of(b, have):
    """Every (kind, label, toolchain, build-key) row of benchmark b."""
    rows = []
    for label, f in b["goose"]:
        if (GOOSE_BENCH / "goose" / f).exists():   # Goose's manifest changes; a row it dropped is not a failure
            for tc in ("gcc", "clang"):
                rows.append(("goose", label, tc, f))
    for c in b["cpp"]:
        for tc in ("g++", "clang++"):
            rows.append(("cpp", c["label"], tc, (c["file"], c["variant"])))
    if have["rust"]:
        for label, f in b["rust"]:
            rows.append(("rust", label, "rustc", f))
    for label, f in b["honk"]:
        if (HERE / "honk" / f).exists():
            for cfg in have["honk"]:
                rows.append(("honk", label, cfg, f))
    return rows


def build_all(h, b, sname, n, rows):
    """Build every row of one benchmark at one size, in parallel."""
    cfiles = {}
    built = {}
    with cf.ThreadPoolExecutor(max_workers=h.a.jobs) as ex:
        futs = {f: ex.submit(h.goose_c, b["name"], f, sname, n)
                for kind, _, _, f in rows if kind == "goose"}
        for f, fu in futs.items():
            cfiles[f] = fu.result()
        jobs = {}
        for row in rows:
            kind, label, tc, key = row
            exe = h.gen / f"{b['name']}_{sname}_{slug(label)}_{slug(tc)}"
            if h.a.skip_build:
                jobs[row] = None
                built[row] = (exe, None) if exe.exists() else (None, "not built")
                continue
            if kind == "goose":
                cc = {"gcc": "gcc", "clang": CLANG}[tc]
                jobs[row] = ex.submit(h.build_goose, cfiles[key], cc, exe)
            elif kind == "cpp":
                cxx = {"g++": "g++", "clang++": CLANGXX}[tc]
                jobs[row] = ex.submit(h.build_cpp, key[0], key[1], n, cxx, exe)
            elif kind == "rust":
                jobs[row] = ex.submit(h.build_rust, key, n, exe)
            else:
                jobs[row] = ex.submit(h.build_honk, key, n, tc, exe)
        for row, fu in jobs.items():
            if fu is not None:
                built[row] = fu.result()
    return built


def geomean(xs):
    xs = [x for x in xs if x and x > 0]
    return math.exp(sum(map(math.log, xs)) / len(xs)) if xs else None


def num(v, d=1):
    return "--" if v is None else f"{v:,.{d}f}"


def load_line():
    la = os.getloadavg()
    busy = subprocess.run(["sh", "-c", "ps -eo stat= | grep -c '^R'"], capture_output=True,
                          text=True).stdout.strip()
    return (f"load average {la[0]:.2f} / {la[1]:.2f} / {la[2]:.2f} on {os.cpu_count()} "
            f"hardware threads, {busy} runnable processes")


def best(res, bench, labels, tcs, size, key="ms"):
    vals = []
    for lbl in labels:
        for tc in tcs:
            m = res.get(bench, {}).get(lbl, {}).get(tc, {}).get(size)
            if m and m.get("ok") and not m.get("bad"):
                vals.append(m[key])
    return min(vals) if vals else None


def report(state, path):
    res, size = state["results"], state["report_size"]
    W = []
    W.append("# Honk against Goose, C++ and Rust\n")
    W.append(f"Generated by `bench/run.py` on {state['date']} at commit `{state['commit']}`.\n")
    W.append(f"* Machine: {state['machine']}.")
    W.append(f"* Load when timing started: {state['load_before']}; when it ended: "
             f"{state['load_after']}. Other workers shared the machine.")
    W.append(f"* Toolchains: {'; '.join(state['toolchains'])}.")
    W.append(f"* Times are the best of {state['reps']} whole-process wall clocks after "
             f"{state['warmups']} discarded warm-up run(s); memory is the largest peak RSS. "
             "Each run is in its own memory-capped scope; nothing is pinned.")
    W.append("* Honk rows, all `--trust=unverified`: `honk-c` is `honkc build -O0` (the C path); `honk-x64` is honkc's own "
             "x64 backend at -O1 (proven facts); `-all` is -O2 (facts of any evidence); "
             "`-admit` is -O2 with `--admit`.\n")
    # Aggregate.
    honk_x64 = ["honk-x64"]
    comps = [("Goose (gcc)", "goose", ["gcc"]), ("Goose (clang)", "goose", ["clang"]),
             ("C++ (g++)", "cpp", ["g++"]), ("C++ (clang++)", "cpp", ["clang++"]),
             ("Rust", "rust", ["rustc"])]
    W.append(f"## Aggregate, {size} size\n")
    W.append("Per benchmark: the fastest row of the other language (any of its "
             "implementations) divided by the fastest Honk port under the given honkc "
             "configuration. Above 1 means Honk is faster. Geometric mean over the "
             "benchmarks both sides have.\n")
    hcfgs = [c for c in HONK_CFGS if c in state["honk_cfgs"]]
    hdr = "| benchmark |" + "".join(f" {c[0]} / {h} |" for h in ["honk-x64"] for c in comps)
    hdr += " honk-x64 vs honk-c |"
    W.append(hdr)
    W.append("|" + "---|" * (2 + len(comps)))
    ratios = {(h, c[0]): [] for h in hcfgs for c in comps}
    xc = []
    for b in BENCHMARKS:
        bn = b["name"]
        if bn not in res:
            continue
        kind_labels = {"goose": [l for l, _ in b["goose"]], "cpp": [c["label"] for c in b["cpp"]],
                       "rust": [l for l, _ in b["rust"]]}
        hl = [l for l, _ in b["honk"]]
        cells = []
        for h in hcfgs:
            hm = best(res, bn, hl, [h], size)
            for cname, kind, tcs in comps:
                o = best(res, bn, kind_labels[kind], tcs, size)
                r = o / hm if o and hm else None
                if r:
                    ratios[(h, cname)].append(r)
                if h == "honk-x64":
                    cells.append(num(r, 2))
        x = best(res, bn, hl, ["honk-x64"], size)
        c = best(res, bn, hl, ["honk-c"], size)
        if x and c:
            xc.append(c / x)
        W.append(f"| {bn} | " + " | ".join(cells) + f" | {num(c / x if x and c else None, 2)} |")
    W.append("| **geomean** | " + " | ".join(
        f"**{num(geomean(ratios[('honk-x64', c[0])]), 2)}**" for c in comps)
        + f" | **{num(geomean(xc), 2)}** |\n")
    W.append("The same geometric means for every honkc configuration:\n")
    W.append("| Honk config |" + "".join(f" vs {c[0]} |" for c in comps))
    W.append("|---|" + "---|" * len(comps))
    for h in hcfgs:
        W.append(f"| {h} | " + " | ".join(
            f"{num(geomean(ratios[(h, c[0])]), 2)} ({len(ratios[(h, c[0])])})" for c in comps)
            + " |")
    W.append("")
    # Per benchmark tables.
    W.append(f"## Per benchmark, {size} size\n")
    W.append("Milliseconds (best wall clock) and peak MB per row. BAD: its checksum "
             "differs from the other rows'. FAIL: it did not build or run.\n")
    for b in BENCHMARKS:
        bn = b["name"]
        if bn not in res:
            continue
        n = b["sizes"][SIZE_NAMES.index(size)]
        W.append(f"### {bn} ({b['param']} = {n:,})\n")
        W.append("| implementation | toolchain | ms | MB |")
        W.append("|---|---|---:|---:|")
        for lbl, tcs in res[bn].items():
            for tc, sizes in tcs.items():
                m = sizes.get(size)
                if not m:
                    continue
                if not m.get("ok"):
                    W.append(f"| {lbl} | {tc} | FAIL ({m.get('note', '')}) | -- |")
                    continue
                ms = num(m["ms"]) + (" BAD" if m.get("bad") else "") + (
                    " (1 run)" if m.get("single") else "")
                W.append(f"| {lbl} | {tc} | {ms} | {num(m['peak'] / 2**20)} |")
        W.append("")
    Path(path).write_text("\n".join(W) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only", default="", help="comma-separated benchmarks")
    ap.add_argument("--sizes", default="large")
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--warmups", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=5)
    ap.add_argument("--honkc", default=str(REPO / "build" / "honkc"))
    ap.add_argument("--honk-configs", default=",".join(HONK_CFGS))
    ap.add_argument("--kinds", default="goose,cpp,rust,honk")
    ap.add_argument("--gen", default=str(REPO / "target" / "bench"))
    ap.add_argument("--report", default=None, help="default <gen>/results.md")
    ap.add_argument("--runcap", default="6G", help="memory cap of each timed run")
    ap.add_argument("--timeout", type=int, default=120, help="seconds per timed run")
    ap.add_argument("--slow", type=float, default=20,
                    help="a first run slower than this many seconds is timed once")
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--report-only", action="store_true")
    ap.add_argument("--goose", default=None, help="a Goose checkout with build/goose (default $GOOSE_HOME)")
    a = ap.parse_args()
    if a.goose:
        global GOOSE_BENCH, GOOSE_EXE
        GOOSE_BENCH = Path(a.goose).resolve() / "bench"
        GOOSE_EXE = Path(os.environ.get("GOOSE_EXE") or Path(a.goose).resolve() / "build" / "goose")
    sys.stdout.reconfigure(line_buffering=True)
    h = Harness(a)
    h.gen.mkdir(parents=True, exist_ok=True)
    statefile = h.gen / "results.json"
    state = json.loads(statefile.read_text()) if statefile.exists() else {"results": {}}
    rpt = a.report or str(h.gen / "results.md")
    if a.report_only:
        report(state, rpt)
        return
    kinds = set(a.kinds.split(","))
    have = {"rust": "rust" in kinds and (GOOSE_BENCH / "rust").is_dir(),
            "honk": [c for c in a.honk_configs.split(",") if c] if "honk" in kinds else []}
    shutil.copy(GOOSE_BENCH / "goose" / "rng.goose", h.gen)
    shutil.copy(GOOSE_BENCH / "rust" / "bench.rs", h.gen)
    shutil.copy(HERE / "honk" / "rng.honk", h.gen)
    subprocess.run(["gcc", "-O2", "-o", h.timeit, HERE / "timeit.c"], check=True)
    only = [s for s in a.only.split(",") if s]
    sizes = [s for s in a.sizes.split(",") if s]
    res = state["results"]
    commit = subprocess.run(["git", "rev-parse", "--short=8", "HEAD"], cwd=REPO,
                            capture_output=True, text=True).stdout.strip()
    goose_commit = subprocess.run(["git", "rev-parse", "--short=8", "HEAD"], cwd=GOOSE_BENCH.parent,
                                  capture_output=True, text=True).stdout.strip()
    ver = lambda argv: subprocess.run(argv, capture_output=True, text=True).stdout.split("\n")[0]
    load_before = load_line()
    print(load_before)
    for b in BENCHMARKS:
        if only and b["name"] not in only:
            continue
        for sname in sizes:
            n = b["sizes"][SIZE_NAMES.index(sname)]
            rows = [r for r in rows_of(b, have) if r[0] in kinds]
            t0 = time.time()
            built = build_all(h, b, sname, n, rows)
            print(f"{b['name']} {sname}: built {len(rows)} rows in {time.time() - t0:.0f} s")
            outs = {}
            timed_out = set()  # Honk ports whose x64 build timed out once
            for row in rows:
                kind, label, tc, _ = row
                exe, note = built[row]
                slot = res.setdefault(b["name"], {}).setdefault(label, {}).setdefault(tc, {})
                if kind == "honk" and "x64" in tc and label in timed_out:
                    # The other optimization levels run the same code shape; another
                    # --timeout each would say nothing new.
                    slot[sname] = dict(ok=False, note="skipped: another x64 row timed out")
                    print(f"  {label:<40} {tc:<15} skipped")
                    continue
                if exe is None:
                    slot[sname] = dict(ok=False, note=note)
                    print(f"  {label:<40} {tc:<15} BUILD FAIL: {note}")
                    continue
                m = h.measure(exe)
                slot[sname] = m
                if m["ok"]:
                    outs[row] = m["out"]
                    print(f"  {label:<40} {tc:<15} {m['ms']:>10.1f} ms {m['peak'] / 2**20:>8.1f} MB")
                else:
                    print(f"  {label:<40} {tc:<15} RUN FAIL: {m['note']}")
                    if m["note"] == "timeout" and "x64" in tc:
                        timed_out.add(label)
            # The checksum oracle: the most common output among the Goose and
            # C++ rows (they agree in Goose's own runs).
            ref = [o for r, o in outs.items() if r[0] in ("goose", "cpp")]
            ref = max(set(ref), key=ref.count) if ref else None
            for row, o in outs.items():
                bad = ref is not None and o != ref
                res[b["name"]][row[1]][row[2]][sname]["bad"] = bad
                if bad:
                    print(f"  !! checksum mismatch: {row[1]} [{row[2]}]")
    state.update(
        date=datetime.now().strftime("%Y-%m-%d %H:%M"), commit=commit, reps=a.reps,
        warmups=a.warmups, report_size=sizes[-1], load_before=load_before,
        load_after=load_line(), honk_cfgs=list(HONK_CFGS),
        machine=f"{ver(['uname', '-srm'])}, {os.cpu_count()} hardware threads",
        toolchains=[ver(["gcc", "--version"]), ver([CLANG, "--version"]),
                    ver(["rustc", "--version"]), f"goose {GOOSE_EXE} at {goose_commit}",
                    f"honkc {a.honkc} at {commit}"])
    statefile.write_text(json.dumps(state, indent=1))
    report(state, rpt)
    print(f"report: {rpt}")


if __name__ == "__main__":
    main()
