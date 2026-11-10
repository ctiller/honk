#!/usr/bin/env python3
"""Cross-check a complete set of recorded integer VCs with Lean and Z3.

This checks the exported implications, not source/model correspondence. The
compiler's extraction and hypotheses remain trusted. Unsupported, admitted, or
missing obligations fail rather than yielding a partially checked result.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile


def run(command, directory, label, success=True):
    result = subprocess.run(command, cwd=directory, capture_output=True, text=True, timeout=600)
    (directory / f"{label}.stdout").write_text(result.stdout)
    (directory / f"{label}.stderr").write_text(result.stderr)
    if success and result.returncode != 0:
        raise RuntimeError(f"{label} exited {result.returncode}: {result.stdout}{result.stderr}")
    return result


def check(args, directory):
    command = [str(args.compiler), "obligations", str(args.source), "--stdlib", str(args.stdlib)]
    report = run([*command, "--message-format", "json"], directory, "obligations")
    entries = [json.loads(line) for line in report.stdout.splitlines()]
    if not entries or "counts" not in entries[-1]:
        raise ValueError("missing obligation summary")
    obligations, counts = entries[:-1], entries[-1]["counts"]
    if not obligations or counts["proven"] != len(obligations):
        raise ValueError("expected a nonempty, complete set of proven obligations")
    if any(o["tier"] != "proven" for o in obligations):
        raise ValueError("obligation lacks a proof")
    lean_file, smt_file = directory / "Obligations.lean", directory / "Obligations.smt2"
    run([*command, "-o", str(lean_file)], directory, "lean-export")
    run([*command, "-o", str(smt_file)], directory, "smt-export")
    lean_source = lean_file.read_text()
    names = re.findall(r"^theorem (ob_\d+)\b", lean_source, re.MULTILINE)
    if names != [f"ob_{i}" for i in range(len(obligations))]:
        raise ValueError("exported Lean declarations do not cover the reported obligations")
    if smt_file.read_text().count("(check-sat)") != len(obligations):
        raise ValueError("exported SMT queries do not cover the reported obligations")
    audit_file = directory / "Audited.lean"
    audit_file.write_text(lean_source + "".join(f"#print axioms {name}\n" for name in names))
    checked = run([args.lean, str(audit_file)], directory, "lean")
    dependencies = {}
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    for name in names:
        free = f"'{name}' does not depend on any axioms"
        match = re.search(r"'" + re.escape(name) + r"' depends on axioms: \[([^]]*)\]", checked.stdout)
        if free in checked.stdout:
            dependencies[name] = []
        elif match:
            dependencies[name] = [a.strip() for a in match[1].split(",") if a.strip()]
            if set(dependencies[name]) - allowed:
                raise ValueError(f"unexpected axiom dependency: {name}: {dependencies[name]}")
        else:
            raise ValueError(f"missing axiom audit: {name}")
    smt = run([args.z3, str(smt_file)], directory, "z3")
    if smt.stdout.splitlines() != ["unsat"] * len(obligations):
        raise ValueError(f"not every VC was unsatisfiable: {smt.stdout}")
    wrong = directory / "Wrong.lean"
    wrong.write_text("import Std\nexample : False := by decide\n")
    control = run([args.lean, str(wrong)], directory, "negative", success=False)
    if control.returncode == 0 or "is false" not in control.stdout:
        raise ValueError("Lean did not reject the false control")
    result = {
        "scope": "recorded VC cross-check; source/model correspondence remains unproved",
        "source": str(args.source),
        "source_sha256": hashlib.sha256(args.source.read_bytes()).hexdigest(),
        "compiler": str(args.compiler),
        "lean": run([args.lean, "--version"], directory, "lean-version").stdout.strip(),
        "z3": run([args.z3, "--version"], directory, "z3-version").stdout.strip(),
        "obligations": obligations,
        "lean_axioms": dependencies,
        "z3_unsat": len(obligations),
        "negative_control": "rejected",
    }
    (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--compiler", required=True, type=Path)
    parser.add_argument("--stdlib", required=True, type=Path)
    parser.add_argument("--lean", default="lean")
    parser.add_argument("--z3", default="z3")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    for key in ("source", "compiler", "stdlib"):
        setattr(args, key, getattr(args, key).resolve(strict=True))
    if args.output:
        args.output.mkdir(parents=True, exist_ok=False)
        check(args, args.output.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="honk-obligation-oracle-") as directory:
            check(args, Path(directory))


if __name__ == "__main__":
    main()
