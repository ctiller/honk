#!/usr/bin/env python3
"""A calc step must check statements in its operands before using step evidence."""
import argparse
from pathlib import Path
import subprocess
import tempfile

CASES = [
    ("valid-left", "calc { ({ calc { 1 == 1; } 1 }) == 1; }", False),
    ("false-left", "calc { ({ calc { 1 == 2; } 1 }) == 1; }", True),
    ("false-right", "calc { 1 == ({ calc { 1 == 2; } 1 }); }", True),
    ("false-next", "calc { 1 == 1; == ({ calc { 1 == 2; } 1 }); }", True),
    ("false-under-sorry", 'calc { ({ calc { 1 == 2; } 1 }) == 1 by sorry("outer"); }', True),
    ("valid-chain", "calc { ({ calc { 1 == 1; } 1 }) == 1; == 1; }", False),
    ("pure-call-bv", "verify(3, 5);", False),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    parser.add_argument("--stdlib", required=True, type=Path)
    args = parser.parse_args()
    compiler, stdlib = args.honkc.resolve(), args.stdlib.resolve()
    failures = 0
    for name, body, reject in CASES:
        source = "program main() / {} {\n    " + body + "\n}\n"
        if name == "pure-call-bv":
            source = ("fn both(x: u8, y: u8) -> u8 { x & y }\n"
                      "fn verify(x: u8, y: u8) {\n"
                      "    calc { both(x, y) == (x & y) by { bv_decide(); }; }\n"
                      "}\n" + source)
        with tempfile.TemporaryDirectory(prefix="honk-calc-claims-") as directory:
            work = Path(directory)
            case = work / (name + ".honk")
            case.write_text(source)
            result = subprocess.run([str(compiler), "check", "--stdlib", str(stdlib), str(case)],
                                    cwd=work, input="", capture_output=True, text=True)
            errors = [line for line in result.stderr.splitlines() if ": error: " in line]
            if reject:
                column = source.splitlines()[1].index("1 == 2") + 1
                diagnostic = f"{case}:2:{column}: error: failed to prove calc step: 2"
                ok = result.returncode == 1 and result.stdout == "" and errors == [diagnostic]
            else:
                ok = result.returncode == 0 and result.stdout == "" and result.stderr == ""
            failures += not ok
            print(("PASS " if ok else "FAIL ") + name, flush=True)
            if not ok:
                print(f"exit {result.returncode}\n{result.stdout}{result.stderr}", flush=True)
    print(f"{len(CASES)} checks, {failures} failures")
    return int(failures != 0)


if __name__ == "__main__":
    raise SystemExit(main())
