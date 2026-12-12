#!/usr/bin/env python3
"""Work land.py runs inside one capped scope, in parallel within it, so a
check takes one cap.sh slot however many processes it runs:

  par.py shards N cmd...   N copies of cmd at once, {k} and {n} in its
                           arguments replaced by the copy's index and N;
                           prints each copy's stdout then stderr, in index
                           order; exits with the highest exit status
  par.py runners --honkc H --root R [--jobs J] [--times F]
                           every testdata runner (runners.py), J at a time,
                           slowest first by F's record of the last run's
                           seconds, with honkfmt built first; prints `FAIL <run.py>#<k>`
                           for each run that exits nonzero and `FAIL <run.py>
                           (not in runners.py)` for each runner it does not list
"""
import argparse, json, os, shutil, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from runners import RUNNERS  # noqa: E402


def run(argv, cwd=None):
    return subprocess.run([str(x) for x in argv], cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True)


def shards(n, cmd):
    with ThreadPoolExecutor(n) as ex:
        got = list(ex.map(lambda k: run([x.replace("{k}", str(k)).replace("{n}", str(n)) for x in cmd]), range(n)))
    for p in got:
        sys.stdout.buffer.write(p.stdout)
        sys.stdout.buffer.write(p.stderr)
    sys.stdout.flush()
    return max((p.returncode for p in got), default=0) & 255


def runners(a):
    root, honkc = Path(a.root).resolve(), str(Path(a.honkc).resolve())
    work = Path(tempfile.mkdtemp(prefix="land-run-"))
    fmt = work / "honkfmt"
    run([honkc, "build", "--trust=unverified", "-O0", "--stdlib", root / "stdlib", "honkfmt/main.honk", "-o", fmt], cwd=root)
    bad = [f"{f.relative_to(root)} (not in runners.py)"
           for f in sorted(root.glob("honkc/**/testdata/*/run.py")) if str(f.relative_to(root)) not in RUNNERS]

    def one(item):
        rel, k, argv = item
        out = work / f"{k}-{rel.replace('/', '_')}"
        argv = [x.format(honkc=honkc, out=out, root=root, honkfmt=fmt) for x in argv]
        t0 = time.monotonic()
        rc = run(["python3", "-B", root / rel, *argv], cwd=root).returncode
        return rel, k, rc, time.monotonic() - t0

    items = [(rel, k, argv) for rel, lists in RUNNERS.items() if (root / rel).exists()
             for k, argv in enumerate(lists)]
    # The slowest first, by the seconds each took last time.
    secs = Path(a.times) if a.times else None
    try:   # (base and candidate may share the file: a torn read is no times)
        last = json.loads(secs.read_text()) if secs and secs.exists() else {}
    except ValueError:
        last = {}
    items.sort(key=lambda it: -last.get(f"{it[0]}#{it[1]}", 60))
    with ThreadPoolExecutor(a.jobs) as ex:
        got = list(ex.map(one, items))
    bad += [f"{rel}#{k}" for rel, k, rc, _ in got if rc != 0]
    for rel, k, _, t in sorted(got, key=lambda g: -g[3])[:5]:
        print(f"runners: {rel}#{k} took {t:.0f}s")
    if secs:
        tmp = secs.with_name(f"{secs.name}.{os.getpid()}")
        tmp.write_text(json.dumps({f"{rel}#{k}": round(t, 1) for rel, k, _, t in got}, indent=1))
        os.replace(tmp, secs)
    shutil.rmtree(work, ignore_errors=True)
    for b in bad:
        print(f"FAIL {b}")
    print(f"runners: {len(items)} runs, {len(bad)} failed")
    return 1 if bad else 0


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "shards":
        return shards(int(sys.argv[2]), sys.argv[3:])
    ap = argparse.ArgumentParser()
    ap.add_argument("what", choices=["runners"])
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--root", required=True)
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--times", help="a JSON file of each run's seconds, read to order them and rewritten")
    return runners(ap.parse_args())


if __name__ == "__main__":
    sys.exit(main())
