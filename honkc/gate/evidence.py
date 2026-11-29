#!/usr/bin/env python3
"""The evidence rule (language §9.3) is enforced, by default, with no switch.

A run-time check automation cannot close needs a `by` that admits it. Each
unproven_* program must be rejected by `check`, `build` and `run` with the
rule's own diagnostic ("unproven ... check"), and no other error; each
admitted_* program must be accepted by all three with no error. honkc runs with no
environment variable that starts with HONK.

  honkc/gate/evidence.py --honkc <honkc> --stdlib <dir> [--cap <cap.sh>]
"""
import argparse, os, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--stdlib", required=True)
    ap.add_argument("--cap", default=None)
    a = ap.parse_args()
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    fails = runs = 0
    with tempfile.TemporaryDirectory() as tmp:
        for f in sorted((HERE / "evidence").glob("*.honk")):
            want_reject = f.name.startswith("unproven_")
            for cmd in (["check"], ["build", "-o", str(Path(tmp) / "a.out")], ["run"]):
                argv = [a.honkc, cmd[0], *cmd[1:], "--stdlib", a.stdlib, str(f)]
                if a.cap:
                    argv = [a.cap, "4G", "timeout", "300", *argv]
                p = subprocess.run(argv, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
                runs += 1
                err = p.stderr.decode(errors="replace")
                errors = [l for l in err.splitlines() if "error:" in l]
                by_rule = bool(errors) and all("unproven " in l and " check" in l for l in errors)
                rejected = p.returncode != 0 and by_rule
                accepted = p.returncode == 0 and not errors
                if (want_reject and not rejected) or (not want_reject and not accepted):
                    fails += 1
                    last = err.strip().splitlines()[-1][-140:] if err.strip() else ""
                    print(f"FAIL {f.name} {cmd[0]}: exit {p.returncode}, "
                          f"{len(errors)} error(s): {errors[0][-140:] if errors else last}")
    print(f"evidence: {runs} runs, {fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
