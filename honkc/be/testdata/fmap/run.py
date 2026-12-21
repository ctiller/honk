#!/usr/bin/env python3
"""Frame maps (`--frame-maps`) on this directory's programs, with an already
built compiler, on each backend and level: a program does the same with
maps as without them; with `--backend x64` its code and data are the same
bytes (.text, .rodata, .data); and the maps' `<file>.ir` reads back
(read.honk) with at least one map, honkc's own names in it (`::`, `#`) only
through ir::parse_printed. (Whether what the maps say is so is
verify/fmap_check.honk's check.)"""
import argparse
import concurrent.futures
import os
from pathlib import Path
import re
import subprocess

LEVELS = ("-O0", "-O1", "-O2")
SECTIONS = (".text", ".rodata", ".data")
# Checks at once (each a compiler run of about 250 MB).
JOBS = 4


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    compiler = str(args.honkc.resolve())
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    stdlib = str(root / "stdlib")
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    failed = []

    def sh(cmd, cwd=root):
        return subprocess.run([str(c) for c in cmd], cwd=cwd, env=env, capture_output=True, text=True,
                              timeout=600)

    def fresh(name):
        d = out / name
        d.mkdir()
        return d

    reader = out / "read"
    q = sh([compiler, "build", "-O0", "--trust=unverified", "--stdlib", stdlib, here / "read.honk", "-o", reader])
    if q.returncode != 0:
        print(f"FAIL read.honk does not build: {q.stderr}")
        return 1
    cases = sorted(p for p in here.glob("*.honk") if p.name != "read.honk")

    def check(case, backend, level):
        bad = []
        tag = f"{case.stem}.{backend}{level}"
        maps = out / f"{tag}.maps"
        # (Each run in a directory of its own: a program may write
        # files where it runs.)
        if backend == "ir":
            run = [compiler, "run", level, "--backend", backend, "--stdlib", stdlib]
            off = sh(run + [case], fresh(f"{tag}.run-off"))
            on = sh(run + [f"--frame-maps={maps}", case], fresh(f"{tag}.run-on"))
        else:
            build = [compiler, "build", level, "--backend", backend, "--trust=unverified", "--stdlib", stdlib]
            q0 = sh(build + [case, "-o", out / f"{tag}.off"])
            q1 = sh(build + [f"--frame-maps={maps}", case, "-o", out / f"{tag}.on"])
            if q0.returncode != 0 or q1.returncode != 0:
                bad.append(f"{tag}: does not build: {q0.stderr}{q1.stderr}")
                return bad
            for sec in SECTIONS:
                for v in ("off", "on"):
                    sh(["objcopy", "-O", "binary", "-j", sec, out / f"{tag}.{v}", out / f"{tag}.{v}{sec}"])
                if (out / f"{tag}.off{sec}").read_bytes() != (out / f"{tag}.on{sec}").read_bytes():
                    bad.append(f"{tag}: {sec} differs with maps")
            off = sh([out / f"{tag}.off"], fresh(f"{tag}.run-off"))
            on = sh([out / f"{tag}.on"], fresh(f"{tag}.run-on"))
        if (off.returncode, off.stdout) != (on.returncode, on.stdout):
            bad.append(f"{tag}: the run differs with maps")
        text = Path(f"{maps}.ir")
        if not text.exists():
            bad.append(f"{tag}: no {text.name}")
            return bad
        r = sh([reader, text])
        m = re.match(r"maps (\d+)\n", r.stdout)
        if r.returncode != 0 or not m or int(m.group(1)) == 0:
            bad.append(f"{tag}: the maps do not read back: {r.stdout}{r.stderr}")
            return bad
        named = re.search(r"%\w*(::\w|#)", text.read_text()) is not None
        if named != ("plain parse rejects" in r.stdout):
            bad.append(f"{tag}: ir::parse takes honkc's own names: {named}, {r.stdout}")
        return bad

    jobs = [(case, backend, level) for case in cases for backend in ("ir", "x64") for level in LEVELS]
    with concurrent.futures.ThreadPoolExecutor(max_workers=JOBS) as pool:
        for bad in pool.map(lambda j: check(*j), jobs):
            failed += bad
    for f in failed:
        print(f"FAIL {f}")
    print(f"fmap: {len(cases)} programs, {len(failed)} failures")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
