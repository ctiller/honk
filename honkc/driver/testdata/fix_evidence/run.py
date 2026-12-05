#!/usr/bin/env python3
"""Golden tests of `honkc fix-evidence` (honkc/driver/fix_evidence_cmd.honk).

Insertion uses `by runtime_check()`; removal accepts that spelling and
blocks. Removal preserves evidence needed by declared or inherited ensures,
including functions that this root does not instantiate.

A .localize case already passes under legacy function evidence; migration
must preserve its observed behavior while matching the local-evidence golden.

For each case <name>.honk with <name>.insert: honkc rejects the case (red:
it has an unproven obligation with no `by`), fix-evidence rewrites a copy
to <name>.insert, a second run changes nothing (idempotent), honkfmt
--check accepts it (with --honkfmt), and the rewritten program builds and
prints <name>.out (green). With <name>.remove the same for fix-evidence
--remove, on a case honkc accepts as it is. With <name>.reject, honkc
check's errors for the case (red), which fix-evidence leaves as it is
unless the case has an <name>.insert as well.
With <name>.xcheck, the cross-check of the judgment against the checks
be/lower emits (--evidence-xcheck=2, on `check`'s own lowering and on
`run --backend x64 -O1`'s): each check emitted where nothing was judged open
(a miss) and each position judged open with none emitted (an extra).
--update writes the goldens.
Run from the repository root:

    honkc/driver/testdata/fix_evidence/run.py --honkc <honkc> [--honkfmt <honkfmt>]
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent


def run(cmd, cwd=None):
    # Every honkc command here judges with the evidence rule on.
    if len(cmd) > 1 and cmd[1] in ("run", "check", "build", "fix-evidence"):
        cmd = [cmd[0], cmd[1], "--evidence-rule", *cmd[2:]]
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=600)
    return p.returncode, p.stdout, p.stderr


def behaviour(honkc, path):
    rc, out, err = run([honkc, "run", str(path)])
    return f"exit {rc}\n{out}"


def errors(err, src):
    return "".join(l.replace(str(src), src.name) + "\n" for l in err.splitlines() if ": error: " in l)


def reject(a, src, golden, tmp):
    name = src.stem
    rc, out, err = run([a.honkc, "check", str(src)])
    got = errors(err, src)
    if a.update:
        golden.write_text(got)
    elif rc == 0 or got != golden.read_text():
        return f"{name} reject: check exits {rc} with {got!r}"
    if src.with_suffix(".insert").exists():
        return None
    work = tmp / f"{name}.reject.honk"
    shutil.copy(src, work)
    rc, out, err = run([a.honkc, "fix-evidence", str(work)])
    if rc != 0 or work.read_text() != src.read_text():
        return f"{name} reject: fix-evidence changed it or failed ({err.strip()})"
    return None


def xcheck(a, src, golden):
    got = ""
    # -O1: -O0 (run's default) keeps every check (tools §7.1), closed or not.
    for cmd in (["check"], ["run", "--backend", "x64", "-O1"]):
        rc, out, err = run([a.honkc, cmd[0], "--evidence-xcheck=2", *cmd[1:], str(src)])
        lines = [l for l in err.splitlines() if l.startswith("evidence xcheck: ")]
        # The case's own lines (the standard library's extras vary with it).
        mine = [l.replace(str(src), src.name) for l in lines if str(src) in l]
        missed = [l.split(", ")[1] for l in lines if " open checks emitted, " in l]
        got += f"{' '.join(cmd)}:\n" + "".join(l + "\n" for l in mine + missed)
    if a.update:
        golden.write_text(got)
    elif got != golden.read_text():
        return f"{src.stem} xcheck: {got!r}"
    return None


def case(a, src, mode, golden, tmp):
    name = src.stem
    if mode == "xcheck":
        return xcheck(a, src, golden)
    if mode == "reject":
        return reject(a, src, golden, tmp)
    rc, out, err = run([a.honkc, "check", str(src)])
    rejected = rc != 0 and ("with no `by`" in err or "failed to prove" in err)
    if mode in ("localize", "remove") and rc != 0:
        return f"{name} {mode}: original program is rejected: {err.strip()}"
    if rejected != (mode == "insert"):
        return f"{name} {mode}: honkc {'accepts' if rc == 0 else 'rejects'} the case as it is: {err.strip()}"
    before = behaviour(a.honkc, src) if mode in ("localize", "remove") else None
    work = tmp / f"{name}.{mode}.honk"
    shutil.copy(src, work)
    flags = ["--remove"] if mode == "remove" else []
    rc, out, err = run([a.honkc, "fix-evidence", *flags, str(work)])
    if rc != 0:
        return f"{name} {mode}: exit {rc}: {err.strip()}"
    got = work.read_text()
    if a.update:
        golden.write_text(got)
    elif got != golden.read_text():
        return f"{name} {mode}: output differs from {golden.name}"
    rc, out, err = run([a.honkc, "fix-evidence", *flags, str(work)])
    if rc != 0 or work.read_text() != got:
        return f"{name} {mode}: not idempotent ({err.strip()})"
    if a.honkfmt:
        rc, out, err = run([a.honkfmt, "--check", str(work)])
        if rc != 0:
            return f"{name} {mode}: not honkfmt-clean"
    want = src.with_suffix(".out")
    got = behaviour(a.honkc, work)
    if before is not None and got != before:
        return f"{name} {mode}: behavior changed from {before!r} to {got!r}"
    if a.update:
        want.write_text(got)
    elif got != want.read_text():
        return f"{name} {mode}: the rewritten program prints {got!r}"
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--honkfmt")
    ap.add_argument("--update", action="store_true")
    a = ap.parse_args()
    fails = []
    n = 0
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        for src in sorted(HERE.glob("*.honk")):
            for mode in ("insert", "localize", "remove", "reject", "xcheck"):
                golden = src.with_suffix("." + mode)
                if not golden.exists():
                    continue
                n += 1
                f = case(a, src, mode, golden, tmp)
                if f:
                    fails.append(f)
    for f in fails:
        print("FAIL", f)
    print(f"fix-evidence: {n - len(fails)} of {n} passed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
