#!/usr/bin/env python3
"""Cross-check the executable Honk integer-model fragment against Lean arithmetic.

This checks finitely many executions, not a refinement theorem for the model or
the compiler. Lean receives observed model outcomes as goals, never hypotheses.
An intentionally false outcome must fail too. The temporary files are retained
only when --output is supplied; that directory must not already exist.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


VALUES = sorted(set(range(-20, 21)) | {-(2**63), -(2**63) + 1, 2**63 - 2, 2**63 - 1})
LEAN_SPEC = """import Std

inductive Outcome where
  | value (n : Int)
  | divide
  | overflow
  deriving DecidableEq

def arithmetic (division : Bool) (a b : Int) : Outcome :=
  if b = 0 then .divide
  else if division then
    let q := Int.tdiv a b
    if q < -9223372036854775808 ∨ q > 9223372036854775807 then .overflow
    else .value q
  else .value (Int.emod a b)

"""


def run(command, directory, label, success=True):
    result = subprocess.run(command, cwd=directory, capture_output=True, text=True, timeout=600)
    (directory / f"{label}.stdout").write_text(result.stdout)
    (directory / f"{label}.stderr").write_text(result.stderr)
    if success and result.returncode != 0:
        raise RuntimeError(f"{label} exited {result.returncode}: {result.stdout}{result.stderr}")
    return result


def goal(index, division, a, b, outcome):
    if outcome.startswith("v "):
        value = int(outcome[2:])
        if not -(2**63) <= value < 2**63:
            raise ValueError(f"out-of-range modeled result: {outcome}")
        term = f"Outcome.value ({value})"
    elif outcome in ("divide", "overflow"):
        term = f"Outcome.{outcome}"
    else:
        raise ValueError(f"invalid model outcome: {outcome!r}")
    return f"theorem check_{index} : arithmetic {str(division).lower()} ({a}) ({b}) = {term} := by decide\n"


def check(args, directory):
    source = """import os;
import proof.integer;
fn show(op: exec_model::IntBinary, a: i64, b: i64) / { Stdio } {
    match exec_model::integer_step(op, a, b) {
        Value v => { print(f"v {v.value}"); },
        CheckDivide => { print("divide"); },
        CheckOverflow => { print("overflow"); },
    }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var values: i64[>..] = [""" + ", ".join(map(str, VALUES)) + """];
    for a in values { for b in values {
        show(exec_model::IntBinary.TruncDiv, a, b);
        show(exec_model::IntBinary.EuclideanMod, a, b);
    } }
}
"""
    (directory / "Probe.honk").write_text(source)
    command = [str(args.compiler), "run", "Probe.honk", "--stdlib", str(args.stdlib)]
    observations = run(command, directory, "model").stdout.splitlines()
    inputs = [(division, a, b) for a in VALUES for b in VALUES for division in (True, False)]
    if len(observations) != len(inputs):
        raise ValueError(f"expected {len(inputs)} outcomes, got {len(observations)}")
    declarations = [goal(i, *v, result) for i, (v, result) in enumerate(zip(inputs, observations))]
    audits = [f"#print axioms check_{i}\n" for i in range(len(inputs))]
    (directory / "Checked.lean").write_text(LEAN_SPEC + "".join(declarations + audits))
    checked = run([args.lean, "Checked.lean"], directory, "lean")
    if checked.stdout.count("does not depend on any axioms") != len(inputs):
        raise ValueError("Lean did not report an axiom-free proof for every observation")
    i = next(i for i, outcome in enumerate(observations) if outcome.startswith("v "))
    wrong = f"v {int(observations[i][2:]) + 1}"
    (directory / "Wrong.lean").write_text(LEAN_SPEC + goal(i, *inputs[i], wrong))
    negative = run([args.lean, "Wrong.lean"], directory, "negative", success=False)
    if negative.returncode == 0 or "is false" not in negative.stdout:
        raise ValueError("the false outcome did not fail through Lean's decision procedure")
    version = run([args.lean, "--version"], directory, "version").stdout.strip()
    model = args.stdlib / "proof/integer.honk"
    result = {
        "scope": "finite semantic cross-check; no general refinement theorem",
        "cases": len(inputs), "axiom_free_proofs": len(inputs),
        "negative_control": "rejected", "lean": version,
        "compiler_command": command,
        "model_sha256": hashlib.sha256(model.read_bytes()).hexdigest(),
    }
    (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", required=True, type=Path)
    parser.add_argument("--stdlib", required=True, type=Path)
    parser.add_argument("--lean", default="lean")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    args.compiler = args.compiler.resolve(strict=True)
    args.stdlib = args.stdlib.resolve(strict=True)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=False)
        check(args, args.output.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="honk-integer-oracle-") as directory:
            check(args, Path(directory))


if __name__ == "__main__":
    main()
