#!/usr/bin/env python3
"""Proof artifacts through a list of Lean kernel checkers (README.md here).

honkc's exports (`honkc obligations <case> -o <case>.lean`, e.g. those
xcheck.py writes to build/xcheck/) are combined into one Lean module, each
export in a namespace of its own, so that the core library they share is
exported and checked once. Lean elaborates the module and lean4export
writes it, with everything it uses, as one export file
(github.com/leanprover/lean4export, NDJSON). Every checker in the list then
checks that file.

A checker list has one checker per line, `name: command`, the command run
by the shell with `$IN` the export file; `#` starts a comment. As in the
Lean Kernel Arena, exit status 0 is accept, 1 reject, 2 decline; anything
else, or running out of time, is an error. The artifacts pass when every
checker in the list accepts them; a reject, decline or error fails them.

Run it capped, from the repository root:
  build/cap.sh 16G timeout 7200 python3 honkc/proof/lean/kcheck.py \
      [--checkers honkc/proof/lean/checkers.txt] [exports...]
Exports default to build/xcheck/*.lean other than the *.check.lean files.
lean4export is not in the repository: LEAN4EXPORT names its built source
directory (default target/lean4export/src), and its lean-toolchain is the
Lean that elaborates the module, so the olean and the exporter agree.
"""
import argparse, glob, os, re, shlex, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))


def read_checkers(path):
    out = []
    for line in open(path):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        name, _, cmd = line.partition(":")
        if not cmd.strip():
            sys.exit(f"kcheck: {path}: no command for checker {name!r}")
        out.append((name.strip(), cmd.strip()))
    if not out:
        sys.exit(f"kcheck: {path}: no checkers")
    return out


PRELUDE_END = "\nend HonkCert\n"
LEMMAS_END = "\n-- HonkCert:"


def combine(exports, out):
    """One module: each export in `namespace K<i>`. Every export opens with
    the same prelude (proof_lean.honk lean_header, then HonkCert when it has
    a _cert theorem); it is written once, at the top, and taken out of each
    export whose own copy is byte for byte the same. An export whose copy
    differs keeps it, in its namespace."""
    texts = [open(e).read() for e in exports]
    for e, t in zip(exports, texts):
        if re.search(r"^import\b", t, re.M):
            sys.exit(f"kcheck: {e}: an export has no imports; this one has")
    full = next((t[:t.index(PRELUDE_END) + len(PRELUDE_END)] for t in texts if PRELUDE_END in t), None)
    lemmas = full[:full.index(LEMMAS_END) + 1] if full and LEMMAS_END in full else None
    shared = 0
    with open(out, "w") as f:
        if full:
            f.write(full + "\n")
        for i, (e, t) in enumerate(zip(exports, texts)):
            if full and t.startswith(full):
                t, shared = t[len(full):], shared + 1
            elif lemmas and t.startswith(lemmas) and LEMMAS_END not in t:
                t, shared = t[len(lemmas):], shared + 1
            f.write(f"-- {os.path.relpath(e)}\nnamespace K{i}\n{t}\nend K{i}\n\n")
    return shared


def run(cmd, timeout, cwd=None, env=None, out=None):
    t = time.time()
    try:
        p = subprocess.run(cmd, shell=isinstance(cmd, str), cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                           stdout=out or subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=timeout)
        return p.returncode, (p.stdout or "") if out is None else "", p.stderr, time.time() - t
    except subprocess.TimeoutExpired:
        return None, "", "timeout", time.time() - t


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--checkers", default=os.path.join(HERE, "checkers.txt"))
    ap.add_argument("--work", default="build/kcheck")
    ap.add_argument("--timeout", type=int, default=3600, help="seconds per checker")
    ap.add_argument("exports", nargs="*")
    a = ap.parse_args()
    checkers = read_checkers(a.checkers)
    exports = a.exports or sorted(p for p in glob.glob("build/xcheck/*.lean") if not p.endswith(".check.lean"))
    if not exports:
        sys.exit("kcheck: no exports")
    x = os.path.abspath(os.environ.get("LEAN4EXPORT", "target/lean4export/src"))
    xbin = os.path.join(x, ".lake/build/bin/lean4export")
    if not os.access(xbin, os.X_OK):
        sys.exit(f"kcheck: no lean4export at {xbin} (set LEAN4EXPORT)")
    work = os.path.abspath(a.work)
    os.makedirs(os.path.join(work, "lib"), exist_ok=True)
    src = os.path.join(work, "HonkArtifacts.lean")
    shared = combine(exports, src)
    print(f"kcheck: {shared} of {len(exports)} exports share the prelude")
    rc, lp, err, _ = run(["lake", "env", "printenv", "LEAN_PATH"], 120, cwd=x)
    if rc != 0:
        sys.exit(f"kcheck: lake env in {x} failed: {err.strip()}")
    env = dict(os.environ, LEAN_PATH=lp.strip() + ":" + os.path.join(work, "lib"))
    olean = os.path.join(work, "lib", "HonkArtifacts.olean")
    rc, out, err, dt = run(["lake", "env", "lean", f"--root={work}", "-o", olean, src], 7200, cwd=x)
    if rc != 0:
        print((out + err)[-3000:])
        sys.exit(f"kcheck: Lean rejected the combined module ({len(exports)} exports)")
    print(f"kcheck: {len(exports)} exports elaborated ({dt:.0f} s)")
    nd = os.path.join(work, "HonkArtifacts.ndjson")
    with open(nd, "w") as f:
        rc, _, err, dt = run([xbin, "HonkArtifacts"], 7200, cwd=work, env=env, out=f)
    if rc != 0:
        sys.exit(f"kcheck: lean4export failed: {err.strip()[-2000:]}")
    print(f"kcheck: exported {os.path.getsize(nd) >> 20} MB ({dt:.0f} s)")
    verdict = {0: "accept", 1: "reject", 2: "decline"}
    bad = 0
    for name, cmd in checkers:
        rc, out, err, dt = run(cmd.replace("$IN", shlex.quote(nd)), a.timeout)
        v = "timeout" if rc is None else verdict.get(rc, f"error (exit {rc})")
        tail = (out + err).strip().splitlines()[-1:] or [""]
        print(f"{name}: {v} ({dt:.0f} s) {tail[0][:200]}")
        bad += v != "accept"
    print(f"kcheck: {len(checkers) - bad} of {len(checkers)} checkers accept {len(exports)} exports")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
