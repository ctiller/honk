#!/usr/bin/env python3
"""Run C value-semantics regressions using an already built compiler."""
import argparse
from pathlib import Path
import subprocess

EXPECTED = {
    "fixed_from_variable": "81004005 5009\n",
    "fixed_from_variable_union": "500 504 9\nM { 4, 500 } M { 4, 500 } M { 4, 500 }\nM { 4, 500 } M { 4, 500 }\n",
    "relative_equality": "true false true false\ntrue true true\ntrue false\n",
    "nonnegative_lengths": "true false true false\n4 false false\n",
    "bounded_length_method": "42\n",
    "return_defer_copy": "1 2 2 1 99\n",
    "bare_pad_copies": (
        "3077 A { 3, 77 } A { 3, 77 } A { 3, 77 }\n"
        "A { 3, 77 } 5 A { 3, 77 }\n"
        "5101 B { 5, 99, 2 } B { 5, 99, 2 } B { 5, 99, 2 }\n"
        "B { 5, 99, 2 } 5 B { 5, 99, 2 }\n"
        "-1 P.C P.C P.C\n"
        "P.C 5 P.C\n"
    ),
}

# The levels a case is built at; the default one alone where none is named.
LEVELS = {
    "fixed_from_variable": ["-O0", "-O1", "-O2"],
    "fixed_from_variable_union": ["-O0", "-O1", "-O2"],
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--honkc", required=True, type=Path)
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    root = Path(__file__).resolve().parents[4]
    failed = 0
    for name, level in [(n, l) for n in EXPECTED for l in LEVELS.get(n, [None])]:
        expected = EXPECTED[name]
        source = Path(__file__).with_name(name + ".honk").resolve()
        result = subprocess.run(
            [str(compiler), "run", *([level] if level else []), "--backend", "c", str(source)],
            cwd=root, capture_output=True, text=True, timeout=120,
        )
        passed = result.returncode == 0 and result.stdout == expected
        print(f"{name}{' ' + level if level else ''}: {'PASS' if passed else 'FAIL'}")
        if not passed:
            failed += 1
            print(f"status {result.returncode}; stdout {result.stdout!r}")
            print(result.stderr)
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
