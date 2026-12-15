#!/usr/bin/env python3
"""The fact table (honkc/CONTRACT.md §2), observed through `--facts`.

1. Only core/facts.honk, the projections (driver/fix_evidence_run.honk) and
   cg's hoisted-check state write the marks `nobc` and `nonneg` of a node.
2. A check bce closes is a `closed bce proven` fact, kept at -O0 and used
   from -O1; one resting on `sorry` is kept at -O1 and used at -O2.
3. A mark with no fact stops the build (`--facts-break`).
4. An assumed contract that bounds an integer variable is a `range` fact,
   and one that says an optional reference is not null a `nonnull` fact;
   on the IR path the compares and selects it decides are gone from -O1
   when proven, and stay below -O2 when it rests on `sorry`.
5. A fuzzed claim nothing applies lowers no other fact's tier.

  honkc/core/testdata/facts/run.py --honkc <honkc> [--stdlib <dir>]
"""
import argparse, os, re, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
WRITERS = {"honkc/core/facts.honk", "honkc/driver/fix_evidence_run.honk", "honkc/driver/stage_facts.honk",
           "honkc/cg/cg_nodes_expr_2.honk"}
# A write of a node's flags (Node.flags: NF_NOBC and NF_NONNEG are the
# marks) that is not nf_with of one other named bit.
FLAGS_WRITE = re.compile(r"nodes\(\)\[[^\]]*\]\.flags\s*=(?!=)([^;]*);")
OTHER_BIT = re.compile(r"\s*(?:core::)?nf_with\([^;]*?\.flags,\s*(?:core::)?NF_(\w+),")


def writes_mark(text):
    for w in FLAGS_WRITE.finditer(text):
        o = OTHER_BIT.match(w.group(1))
        if o is None or o.group(1) in ("NOBC", "NONNEG"):
            return True
    return False


def facts(a, src, level, extra=()):
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    with tempfile.TemporaryDirectory() as d:
        p = subprocess.run([a.honkc, "build", "--trust=unverified", level, "--facts", *extra, "--stdlib", a.stdlib, str(src), "-o",
                            str(Path(d) / "x")], capture_output=True, text=True, env=env)
        if "--opt-dump" in extra and p.returncode == 0:
            p.stderr += "\nOUT " + subprocess.run([str(Path(d) / "x")], capture_output=True, text=True,
                                                 env=env).stdout.strip()
    name = Path(src).name
    return p.returncode, [l.split()[1:5] + [l.rsplit("/", 1)[-1]] for l in p.stderr.splitlines()
                          if l.startswith("FACT ") and l.rsplit("/", 1)[-1].startswith(name + ":")], p.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--stdlib", default=str(ROOT / "stdlib"))
    a = ap.parse_args()
    bad = []
    for f in sorted((ROOT / "honkc").rglob("*.honk")):
        rel = str(f.relative_to(ROOT))
        if rel not in WRITERS and "testdata" not in rel and writes_mark(f.read_text(errors="replace")):
            bad.append(f"{rel}: writes a node's nobc or nonneg outside the fact table")
    want = {  # (probe, level): a line that must be there
        ("loop.honk", "-O0"): ["closed", "bce", "proven", "kept", "loop.honk:10:15"],
        ("loop.honk", "-O1"): ["closed", "bce", "proven", "used", "loop.honk:10:15"],
        ("sorry_index.honk", "-O1"): ["closed", "bce", "sorry", "kept", "sorry_index.honk:8:13"],
        ("sorry_index.honk", "-O2"): ["closed", "bce", "sorry", "used", "sorry_index.honk:8:13"],
        ("claim.honk", "-O1"): ["closed", "bce", "proven", "used", "claim.honk:20:18"],
    }
    for (probe, level), line in want.items():
        src = HERE / probe if (HERE / probe).exists() else ROOT / "honkc/driver/testdata/levels" / probe
        rc, got, err = facts(a, src, level)
        if rc != 0 or line not in got:
            bad.append(f"{probe} {level}: no `{' '.join(line)}` (exit {rc}; got {got[:6]})")
    rc, got, err = facts(a, HERE / "loop.honk", "-O1", ["--facts-break"])
    if rc == 0 or "fact table: a closed mark with no fact" not in err:
        bad.append(f"--facts-break: the build went on (exit {rc})")
    # 4: the function's compares (or selects) after be/opt, and what the program prints.
    def count(err, fn, op):
        body = re.search(r"^function %s\d+_" + fn + r"\(.*?^}", err, re.S | re.M)
        return len(re.findall(r"\b" + op + r"\b", body.group(0))) if body else -1
    for probe, fn, level, prop, tier_used, op, n, out in [
            ("range.honk", "clamp_idx", "-O0", "range", "proven kept", "icmp", 2, "1"),
            ("range.honk", "clamp_idx", "-O1", "range", "proven used", "icmp", 0, "1"),
            ("range_sorry.honk", "pick", "-O1", "range", "sorry kept", "icmp", 1, "-7"),
            ("range_sorry.honk", "pick", "-O2", "range", "sorry used", "icmp", 0, None),
            ("nonnull.honk", "second", "-O1", "nonnull", "sorry kept", "select", 2, "7"),
            ("nonnull.honk", "second", "-O2", "nonnull", "sorry used", "select", 0, "7")]:
        rc, got, err = facts(a, HERE / probe, level, ["--backend", "x64", "--opt-dump"])
        line = [l for l in got if l[0] == prop and l[1] == "assume"]
        if rc != 0 or not line or " ".join(line[0][2:4]) != tier_used:
            bad.append(f"{probe} {level}: no `{prop} assume {tier_used}` (exit {rc}; got {got[:4]})")
        elif count(err, fn, op) != n:
            bad.append(f"{probe} {level}: {count(err, fn, op)} {op} left in {fn}, expected {n}")
        elif out is not None and not err.endswith("\nOUT " + out):
            bad.append(f"{probe} {level}: prints {err.rsplit('OUT ', 1)[-1]!r}, expected {out!r}")
    for b in bad:
        print("FAIL", b)
    print(f"facts: {len(bad)} failure(s)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
