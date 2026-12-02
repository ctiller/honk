#!/usr/bin/env python3
"""The fact table (honkc/CONTRACT.md §2), observed through `--facts`.

1. Only core/facts.honk, the projections (driver/fix_evidence_run.honk) and
   cg's hoisted-check state write the marks `nobc` and `nonneg` of a node.
2. A check bce closes is a `closed bce proven` fact, kept at -O0 and used
   from -O1; one resting on `sorry` is kept at -O1 and used at -O2.
3. A mark with no fact stops the build (`--facts-break`).

  honkc/core/testdata/facts/run.py --honkc <honkc> [--stdlib <dir>]
"""
import argparse, os, re, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
WRITERS = {"honkc/core/facts.honk", "honkc/driver/fix_evidence_run.honk", "honkc/driver/stage_facts.honk",
           "honkc/cg/cg_nodes_expr_2.honk"}
MARK = re.compile(r"nodes\(\)\[[^\]]*\]\.(nobc|nonneg)\s*=[^=]")


def facts(a, src, level, extra=()):
    with tempfile.TemporaryDirectory() as d:
        p = subprocess.run([a.honkc, "build", level, "--facts", *extra, "--stdlib", a.stdlib, str(src), "-o",
                            str(Path(d) / "x")], capture_output=True, text=True,
                           env={k: v for k, v in os.environ.items() if not k.startswith("HONK")})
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
        if rel not in WRITERS and "testdata" not in rel and MARK.search(f.read_text(errors="replace")):
            bad.append(f"{rel}: writes a node's nobc or nonneg outside the fact table")
    want = {  # (probe, level): a line that must be there
        ("loop.honk", "-O0"): ["closed", "bce", "proven", "kept", "loop.honk:10:15"],
        ("loop.honk", "-O1"): ["closed", "bce", "proven", "used", "loop.honk:10:15"],
        ("sorry_index.honk", "-O1"): ["closed", "bce", "sorry", "kept", "sorry_index.honk:8:13"],
        ("sorry_index.honk", "-O2"): ["closed", "bce", "sorry", "used", "sorry_index.honk:8:13"],
    }
    for (probe, level), line in want.items():
        src = HERE / probe if (HERE / probe).exists() else ROOT / "honkc/driver/testdata/levels" / probe
        rc, got, err = facts(a, src, level)
        if rc != 0 or line not in got:
            bad.append(f"{probe} {level}: no `{' '.join(line)}` (exit {rc}; got {got[:6]})")
    rc, got, err = facts(a, HERE / "loop.honk", "-O1", ["--facts-break"])
    if rc == 0 or "fact table: a closed mark with no fact" not in err:
        bad.append(f"--facts-break: the build went on (exit {rc})")
    for b in bad:
        print("FAIL", b)
    print(f"facts: {len(bad)} failure(s)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
