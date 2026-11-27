#!/usr/bin/env python3
"""Compare Honk's x64 backend with equivalent Goose programs on Linux.

Run inside a resource-capped scope; builds and measurements are serialized.
Example: run.py --honkc /path/honkc --goose /path/goose --goose-root /src/goose
    --out /tmp/comparison --sizes small medium --runs 7
Goose uses its benchmark harness's standalone C, -O2 and 2 GiB stack reserve.
Honk uses the default proven evidence tier, with no admitted proofs.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import signal
import shutil
import statistics
import subprocess
import time


REVISION = "2239b92eb2ae0e8f390f98640b09ff57a17698fc"
SIZES = {"sum": [1000000, 16000000, 128000000],
         "push": [1000000, 16000000, 64000000],
         "bintrees": [15, 17, 19], "blur": [1024, 2048, 8192],
         "tree": [16, 20, 24], "particles": [100000, 1000000, 4000000],
         "strlist": [200000, 2000000, 8000000], "interp": [16, 20, 24],
         "records": [500000, 4000000, 16000000],
         "particles_scalar": [100000, 1000000, 4000000],
         "graph": [100000, 500000, 2000000],
         "graph_csr": [100000, 500000, 2000000],
         "blur_rows": [1024, 2048, 8192],
         "words": [500000, 4000000, 16000000],
         "words_dictionary": [500000, 4000000, 16000000]}
SIZE_NAMES = ["small", "medium", "large"]
SOURCES = {"records": "records_var"}
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def source_digest():
    result = hashlib.sha256()
    for directory in ["honkc", "stdlib", "crates/honk0/src/runtime"]:
        for path in sorted((ROOT / directory).rglob("*")):
            if path.is_file() and path.suffix in [".honk", ".rs"]:
                result.update(str(path.relative_to(ROOT)).encode() + b"\0")
                result.update(bytes.fromhex(digest(path)))
    return result.hexdigest()


def capture(command, cwd, env=None):
    with subprocess.Popen([str(x) for x in command], cwd=cwd, env=env,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, start_new_session=True) as child:
        try:
            stdout, stderr = child.communicate(timeout=600)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid, signal.SIGKILL)
            child.communicate()
            raise
        return subprocess.CompletedProcess(command, child.returncode, stdout, stderr)


def build(command, cwd, log, env=None):
    result = capture(command, cwd, env)
    log.write_bytes(result.stdout + result.stderr)
    if result.returncode:
        raise RuntimeError(f"build exited {result.returncode}: {log}")
    return result


def sized(source, dest, count):
    text, replacements = re.subn(r"^(let \w+ = )\d+(;[^\n]*BENCH_N[^\n]*)$",
                                lambda m: f"{m[1]}{count}{m[2]}",
                                source.read_text(), flags=re.M)
    if replacements != 1:
        raise RuntimeError(f"expected one BENCH_N in {source}")
    dest.write_text(text)


def measure(exe, directory, tag):
    timing = directory / f"{tag}.time"
    started = time.perf_counter_ns()
    result = capture(["/usr/bin/time", "-f", "%U %S %M", "-o", timing, exe], directory)
    elapsed = (time.perf_counter_ns() - started) / 1e6
    (directory / f"{tag}.stdout").write_bytes(result.stdout)
    (directory / f"{tag}.stderr").write_bytes(result.stderr)
    if result.returncode or result.stderr:
        raise RuntimeError(f"{tag}: exit {result.returncode} or unexpected stderr")
    user, system, rss = timing.read_text().split()
    return result.stdout, {"wall_ms": elapsed, "cpu_ms": 1000 * (float(user) + float(system)),
                           "peak_rss_kib": int(rss)}


def compare(args, name, size):
    directory = args.out / f"{name}-{size}"
    directory.mkdir()
    count = SIZES[name][SIZE_NAMES.index(size)]
    hsrc = directory / f"{name}.honk"
    gsrc = directory / f"{name}.goose"
    stem = SOURCES.get(name, name)
    sized(HERE / f"{stem}.honk", hsrc, count)
    sized(args.goose_root / "bench/goose" / f"{stem}.goose", gsrc, count)
    shutil.copyfile(HERE / "rng.honk", directory / "rng.honk")
    shutil.copyfile(args.goose_root / "bench/goose/rng.goose", directory / "rng.goose")
    gc = directory / "goose.c"
    gexe = directory / "goose.exe"
    hexe = directory / "honk.exe"
    build([args.goose, "-O2", "--standalone", "-o", gc, gsrc],
          args.goose_root, directory / "goose.build.log")
    build([args.cc, "-O2", "-DGS_STACK_RESERVE=2147483648ull", gc,
           "-o", gexe, "-pthread", "-lm", "-ldl"], directory, directory / "cc.build.log")
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONKC_")}
    env.update(HONKC_X64_KEEP="1", HONKC_OPT_TRUST="proven", HONKC_OPT_STATS="1",
               HONK_STDLIB=str(ROOT / "stdlib"), HONK_CC=args.cc, TMPDIR=str(directory))
    result = build([args.honkc, "run", "--backend", "x64", hsrc], ROOT,
                   directory / "honk.build.log", env)
    match = re.search(rb"^x64: kept (.+)$", result.stderr, re.M)
    if not match:
        raise RuntimeError("honkc did not report a kept x64 executable")
    kept = Path(os.fsdecode(match[1])).resolve()
    if not kept.is_relative_to(directory) or not (kept / "prog").is_file():
        raise RuntimeError(f"unexpected x64 output directory: {kept}")
    shutil.copyfile(kept / "prog", hexe)
    hexe.chmod(0o755)
    expected, _ = measure(gexe, directory, "goose-oracle")
    if not expected or result.stdout != expected:
        raise RuntimeError(f"{name}/{size}: compiler-run checksum differs from Goose")
    samples = {"honk": [], "goose": []}
    executables = {"honk": hexe, "goose": gexe}
    # Two warmups, then alternate which implementation runs first.
    for iteration in range(args.runs + 2):
        order = ["honk", "goose"] if iteration % 2 == 0 else ["goose", "honk"]
        for implementation in order:
            output, sample = measure(executables[implementation], directory,
                                     f"{implementation}-{iteration}")
            if output != expected:
                raise RuntimeError(f"{name}/{size}: {implementation} checksum differs")
            if iteration >= 2:
                samples[implementation].append(sample)
    medians = {key: statistics.median(s["wall_ms"] for s in values)
               for key, values in samples.items()}
    row = {"program": name, "size": size, "n": count, "stdout": expected.decode(),
           "samples": samples, "median_wall_ms": medians,
           "honk_over_goose": medians["honk"] / medians["goose"],
           "binary_sha256": {k: digest(v) for k, v in executables.items()},
           "source_sha256": {p.name: digest(p) for p in [hsrc, gsrc, directory / "rng.honk",
                                                          directory / "rng.goose"]}}
    (directory / "result.json").write_text(json.dumps(row, indent=2) + "\n")
    print(f"{name:8} {size:6} honk {medians['honk']:.2f} ms; "
          f"goose {medians['goose']:.2f} ms; ratio {row['honk_over_goose']:.3f}", flush=True)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["honkc", "goose", "goose-root", "out"]:
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--sizes", nargs="+", choices=SIZE_NAMES, default=["small"])
    parser.add_argument("--programs", nargs="+", choices=list(SIZES), default=list(SIZES))
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    if args.runs < 3:
        parser.error("--runs must be at least 3")
    for name in ["honkc", "goose", "goose_root", "out"]:
        setattr(args, name, getattr(args, name).resolve())
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=args.goose_root).decode().strip()
    if revision != REVISION:
        parser.error(f"Goose benchmark sources must be at {REVISION}")
    dirty = subprocess.check_output(["git", "status", "--porcelain", "--", "bench/goose", "bench/run_bench.py"],
                                    cwd=args.goose_root)
    if dirty:
        parser.error("Goose benchmark sources have local changes")
    args.out.mkdir(parents=True, exist_ok=False)
    metadata = {"goose_revision": revision, "host": platform.platform(),
                "cpu_affinity": sorted(os.sched_getaffinity(0)),
                "honk_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip(),
                "honk_source_sha256": source_digest(),
                "compiler_sha256": {"honkc": digest(args.honkc), "goose": digest(args.goose)},
                "cc": subprocess.check_output([args.cc, "--version"]).decode().splitlines()[0],
                "runs": args.runs, "warmups": 2,
                "timing": "whole-process wall time including GNU time launch; median; lower ratio is better"}
    (args.out / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    try:
        rows = [compare(args, name, size) for name in args.programs for size in args.sizes]
    except (RuntimeError, subprocess.SubprocessError) as error:
        (args.out / "failure.txt").write_text(str(error) + "\n")
        raise SystemExit(str(error)) from error
    (args.out / "results.json").write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    main()
