#!/usr/bin/env python3
"""`honkc build -o <out>` that cannot be written fails at once.

An output whose directory does not exist, whose directory is a file, or
that is itself a directory: the build must stop before compiling, with
status 1 and an error naming the output, writing nothing; the same build
into a directory that exists succeeds and its program runs.

  honkc/driver/testdata/build_outdir/run.py --honkc <honkc> --out <dir> [--stdlib <dir>]
"""
import argparse, os, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--stdlib", default=str(HERE.parents[3] / "stdlib"))
    a = ap.parse_args()
    a.honkc = str(Path(a.honkc).resolve())
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    out = Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    fails = 0

    missing = out / "no-such-dir" / "hello"
    t0 = time.time()
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(missing)],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    err = p.stderr.decode(errors="replace")
    if p.returncode != 1 or "directory does not exist" not in err or missing.exists():
        print(f"FAIL missing directory: status {p.returncode}, stderr {err.strip()[:300]!r}")
        fails += 1
    else:
        print(f"PASS missing directory refused ({time.time() - t0:.1f} s)")

    (out / "afile").write_bytes(b"")
    (out / "adir").mkdir(exist_ok=True)
    for name, target, want in (("directory is a file", out / "afile" / "x", "a file stands where its directory would"),
                               ("output is a directory", out / "adir", "it is a directory"),
                               ("output ends in /", str(out / "adir") + "/", "it is a directory")):
        t0 = time.time()
        p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(target)],
                           env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
        err = p.stderr.decode(errors="replace")
        if p.returncode != 1 or want not in err or time.time() - t0 > 30:
            print(f"FAIL {name}: status {p.returncode}, stderr {err.strip()[:300]!r}")
            fails += 1
        else:
            print(f"PASS {name} refused ({time.time() - t0:.1f} s)")

    # A directory that exists but cannot be written (skipped as root, who
    # can write it anyway).
    ro = out / "ro"
    ro.mkdir(exist_ok=True)
    ro.chmod(0o555)
    if os.access(ro, os.W_OK):
        print("SKIP read-only directory: writable as this user")
    else:
        t0 = time.time()
        p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(ro / "x")],
                           env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
        err = p.stderr.decode(errors="replace")
        if p.returncode != 1 or "error: cannot write the output" not in err or time.time() - t0 > 30:
            print(f"FAIL read-only directory: status {p.returncode}, stderr {err.strip()[:300]!r}")
            fails += 1
        else:
            print(f"PASS read-only directory refused ({time.time() - t0:.1f} s)")
    ro.chmod(0o755)

    # Outputs a linker replaces (it makes the file anew), which build
    # writes: a read-only file in a writable directory, a dangling symbolic
    # link (left a link, its target the program), and an empty -o (the
    # default output). A FIFO is refused promptly by the linker, not waited
    # on.
    rof = out / "rofile"
    rof.write_bytes(b"old")
    rof.chmod(0o444)
    dl = out / "dangling"
    if dl.is_symlink():
        dl.unlink()
    if (out / "dangling-target").exists():
        (out / "dangling-target").unlink()
    dl.symlink_to("dangling-target")
    for name, target in (("read-only file", rof), ("dangling link", dl)):
        p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(target)],
                           env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
        r = subprocess.run([str(target)], capture_output=True, timeout=60) if p.returncode == 0 else None
        ok = r is not None and r.returncode == 0 and r.stdout == b"hello\n"
        if name == "dangling link":
            ok = ok and dl.is_symlink() and (out / "dangling-target").exists()
        if not ok:
            print(f"FAIL {name}: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
            fails += 1
        else:
            print(f"PASS {name} built")
    # A name an earlier build may have left, of a file or a directory, does
    # not stop a build, and is left as it was.
    (out / ".honkc-probe-1").write_bytes(b"KEEP")
    (out / ".honkc-probe-2").mkdir(exist_ok=True)
    (out / ".beside.honkc-write-probe").write_bytes(b"KEEP")
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(out / "beside")],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    if p.returncode != 0 or (out / ".honkc-probe-1").read_bytes() != b"KEEP" or not (out / ".honkc-probe-2").is_dir() or (out / ".beside.honkc-write-probe").read_bytes() != b"KEEP":
        print(f"FAIL leftover probe names: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS leftover probe names left alone")
    (out / ".honkc-probe-1").unlink()
    (out / ".honkc-probe-2").rmdir()
    (out / ".beside.honkc-write-probe").unlink()
    longname = out / ("n" * 240)
    if longname.exists():
        longname.unlink()
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(longname)],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    if p.returncode != 0:
        print(f"FAIL 240-byte name: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS 240-byte name built")
    fifo = out / "fifo"
    if not fifo.exists():
        os.mkfifo(fifo)
    t0 = time.time()
    try:
        p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(fifo)],
                           env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
        if p.returncode == 0:
            print("FAIL fifo: built")
            fails += 1
        else:
            print(f"PASS fifo refused ({time.time() - t0:.1f} s)")
    except subprocess.TimeoutExpired:
        print("FAIL fifo: build waited on it")
        fails += 1
    work = out / "emptyo"
    work.mkdir(exist_ok=True)
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", ""],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600, cwd=work)
    if p.returncode != 0 or not (work / "hello").exists():
        print(f"FAIL empty -o: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS empty -o builds the default output")

    # In a directory no file can be made in, an output that is a device, or
    # a dangling link whose target's directory is writable, is left to the
    # linker.
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", "/dev/null"],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    if p.returncode != 0:
        print(f"FAIL /dev/null: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS /dev/null built")
    rd = out / "rodl"
    rd.mkdir(exist_ok=True)
    rd.chmod(0o755)
    for x in ("dl", "dl-target"):
        if (rd / x).is_symlink() or (rd / x).exists():
            (rd / x).unlink()
    if (out / "rodl-target").exists():
        (out / "rodl-target").unlink()
    (rd / "dl").symlink_to("../rodl-target")
    rd.chmod(0o555)
    if os.access(rd, os.W_OK):
        print("SKIP dangling link in a read-only directory: writable as this user")
    else:
        p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(rd / "dl")],
                           env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
        r = subprocess.run([str(rd / "dl")], capture_output=True, timeout=60) if p.returncode == 0 else None
        if r is None or r.stdout != b"hello\n":
            print(f"FAIL dangling link in a read-only directory: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
            fails += 1
        else:
            print("PASS dangling link in a read-only directory built")
    rd.chmod(0o755)
    stray = [str(x) for x in out.rglob("*") if x.name.startswith(".honkc-probe-") or x.name.endswith(".honkc-write-probe")]
    if stray:
        print(f"FAIL probe files left: {stray}")
        fails += 1

    good = out / "hello"
    p = subprocess.run([a.honkc, "build", "--trust=unverified", "--stdlib", a.stdlib, str(HERE / "hello.honk"), "-o", str(good)],
                       env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
    r = subprocess.run([str(good)], capture_output=True, timeout=60) if p.returncode == 0 else None
    if r is None or r.returncode != 0 or r.stdout != b"hello\n":
        print(f"FAIL existing directory: build status {p.returncode}, {p.stderr.decode(errors='replace').strip()[:300]!r}")
        fails += 1
    else:
        print("PASS existing directory builds and runs")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
