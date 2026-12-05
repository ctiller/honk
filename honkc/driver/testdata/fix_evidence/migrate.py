#!/usr/bin/env python3
"""Move body checks to local evidence across an explicit set of program roots.

Run from the repository root with a newly built compiler. Each --root accepts
one program's input files. All roots are planned before shared files change;
removal is planned afresh after insertion. Keep the plan directory for review.
"""
import argparse
from pathlib import Path
import subprocess


def run(cmd):
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    if result.stderr:
        print(result.stderr, end="")
    if result.returncode:
        raise SystemExit(result.returncode)
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True)
    parser.add_argument("--stdlib", default="stdlib")
    parser.add_argument("--root", action="append", nargs="+", required=True)
    parser.add_argument("--plans", type=Path, required=True)
    parser.add_argument("--inline", action="store_true")
    args = parser.parse_args()
    args.plans.mkdir(parents=True, exist_ok=False)
    compiler = str(Path(args.honkc).resolve())
    base = [compiler, "fix-evidence", "--stdlib", str(Path(args.stdlib).resolve())]
    for phase, flags in (("insert", []), ("remove", ["--remove"])):
        plans = []
        for index, root in enumerate(args.root):
            text = run([*base, *flags, "--stdlib-sites", "--list", *(str(Path(p).resolve()) for p in root)])
            plan = args.plans / f"{phase}-{index:04d}.plan"
            plan.write_text(text)
            plans.append(str(plan))
            for line in text.splitlines():
                if " skip " in line and not line.endswith((" covered", " by")):
                    print(f"Review: {line}")
        run([*base, "--apply", *(["--inline"] if args.inline else []), *plans])


if __name__ == "__main__":
    main()
