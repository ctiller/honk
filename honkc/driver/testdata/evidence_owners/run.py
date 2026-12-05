#!/usr/bin/env python3
"""Check lexical evidence ownership and quantified refinement goals."""
import argparse
from pathlib import Path
import subprocess
import tempfile


MAIN = """program main(args: const u8[:][:]) -> i64 / {} {
    let xs: i64[1] = [7];
    return at(xs[..], args.len);
}
"""


def cases():
    functions = [
        ("function-body", "xs[i]", " by runtime_check()", "", "unproven index check"),
        ("local-body", "xs[i] by runtime_check()", "", "", None),
        ("inner-mask", "{ xs[i] by {} } by runtime_check()", "", "", "unproven index check"),
        ("shadowed-check", "xs[i] by runtime_check()", "", "fn runtime_check() {}\n", "unproven index check"),
        ("nested-check", "fn runtime_check() {}\n    xs[i] by runtime_check()", "", "", "unproven index check"),
    ]
    for name, body, evidence, prefix, error in functions:
        source = prefix + "fn at(xs: const i64[:], i: i64) -> i64 {\n    " + body + "\n}" + evidence + "\n" + MAIN
        yield name, source, error
    refinements = [
        ("forall-reflexive", "forall b: bool, it == it", True),
        ("forall-false", "forall b: bool, it != it", False),
        ("forall-binder-false", "forall b: bool, b == true", False),
        ("exists-false", "exists b: bool, it != it", False),
        ("forall-known-value", "forall b: bool, it == 0", True),
    ]
    for name, claim, valid in refinements:
        source = "program main() / {} {\n    let x: i64 where " + claim + " = 0;\n}\n"
        yield name, source, None if valid else "failed to prove refinement"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[4])
    args = parser.parse_args()
    failed = 0
    count = 0
    with tempfile.TemporaryDirectory(prefix="honk-evidence-owners-") as directory:
        for name, source, error in cases():
            case = Path(directory) / (name + ".honk")
            case.write_text(source)
            result = subprocess.run(
                [args.honkc, "check", "--evidence-rule", "--stdlib", str(args.repo / "stdlib"), str(case)],
                capture_output=True, text=True, timeout=60,
            )
            ok = result.returncode == (0 if error is None else 1)
            if error is not None:
                ok = ok and error in result.stderr
            count += 1
            failed += not ok
            print(("PASS " if ok else "FAIL ") + name, flush=True)
            if not ok:
                print(f"exit {result.returncode}\n{result.stdout}{result.stderr}")
    print(f"{count} cases, {failed} failures")
    return int(failed != 0)


if __name__ == "__main__":
    raise SystemExit(main())
