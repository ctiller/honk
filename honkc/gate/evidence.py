#!/usr/bin/env python3
"""The evidence rule (language §9.3) is enforced, by default, with no switch.

A run-time check automation cannot close needs a `by` that admits it. Each
unproven_<kind> program must be rejected by `check`, `build` and `run`:
status 1 (tools §7.3), and every line on standard error the rule's own
diagnostic for a <kind> check in that program, at one of its lines and a
column from 1 (one of the
forms fix_evidence_rule.honk's rule_msg writes, matched whole: an
"internal error: an unproven ... check" is not the rule's verdict); each
admitted_* program must be accepted by all three with no error. honkc runs
with no environment variable that starts with HONK.

Before the probes, a self-test matches the diagnostics in
evidence/selftest.txt and fails on each one judged against its label.

  honkc/gate/evidence.py --honkc <honkc> --stdlib <dir> [--cap <cap.sh>]
  honkc/gate/evidence.py --self-test
"""
import argparse, os, re, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
KINDS = ("index", "overflow", "divide", "convert", "capacity", "range",
         "assert", "ensures", "invariant", "decreases", "requires", "proof")
# rule_msg's three forms, after `<path>:<line>:<col>: error: `.
FORMS = (
    r"unproven (?P<k>[a-z]+) check: the `by` around `[^`]*` neither proves it nor runs it; "
    r"prove it or add `runtime_check\(\);` \(proofs §4\.1\)",
    r"unproven (?P<k>[a-z]+) check with no `by`: automation cannot show the code here safe; "
    r"prove it or write `by \{ runtime_check\(\); \}` around it \(proofs §4\.1\)",
    r"unproven (?P<k>[a-z]+) check with no `by`: automation cannot show `[^`]+` safe; "
    r"prove it or write `by \{ runtime_check\(\); \}` \(proofs §4\.1\)",
)
RULE = [re.compile(r"^(?P<path>\S.*):(?P<line>\d+):(?P<col>\d+): error: " + f + r"$") for f in FORMS]


def rule_diag(line, kind, path, nlines):
    """Whether line is the rule's own diagnostic for a `kind` check at a
    position (line 1..nlines, column 1 on) in the file path."""
    for r in RULE:
        m = r.match(line)
        if (m and m.group("k") == kind and kind in KINDS and m.group("path") == path
                and 1 <= int(m.group("line")) <= nlines and int(m.group("col")) >= 1):
            return True
    return False


def self_test():
    """FAIL lines for each selftest.txt diagnostic judged against its label:
    `yes <kind> <line>` must match, `no <kind> <line>` must not."""
    fails, n = [], 0
    for raw in (HERE / "evidence" / "selftest.txt").read_text().splitlines():
        if not raw.strip() or raw.startswith("#"):
            continue
        want, kind, line = raw.split(" ", 2)
        n += 1
        if rule_diag(line, kind, "/r/p.honk", 20) != (want == "yes"):
            fails.append(f"FAIL self-test: {want} {kind}: {line[:120]}")
    if n == 0:
        fails.append("FAIL self-test: evidence/selftest.txt has no cases")
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc")
    ap.add_argument("--stdlib")
    ap.add_argument("--cap", default=None)
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    st = self_test()
    for l in st:
        print(l)
    if a.self_test:
        print(f"evidence self-test: {len(st)} failed")
        return 1 if st else 0
    if not a.honkc or not a.stdlib:
        ap.error("--honkc and --stdlib are required")
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONK")}
    fails = len(st)
    runs = 0
    with tempfile.TemporaryDirectory() as tmp:
        for f in sorted((HERE / "evidence").glob("*.honk")):
            want_reject = f.name.startswith("unproven_")
            kind = f.stem[len("unproven_"):] if want_reject else None
            nlines = len(f.read_text().splitlines())
            for cmd in (["check"], ["build", "-o", str(Path(tmp) / "a.out")], ["run"]):
                argv = [a.honkc, cmd[0], *cmd[1:], "--stdlib", a.stdlib, str(f)]
                if a.cap:
                    argv = [a.cap, "4G", "timeout", "300", *argv]
                p = subprocess.run(argv, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)
                runs += 1
                err = p.stderr.decode(errors="replace")
                lines = [l for l in err.splitlines() if l.strip()]
                errors = [l for l in lines if "error" in l]
                # Rejected: status 1 (tools §7.3) and every line on stderr
                # the rule's diagnostic for this file, nothing else.
                rejected = (p.returncode == 1 and bool(lines)
                            and all(rule_diag(l, kind, str(f), nlines) for l in lines))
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
