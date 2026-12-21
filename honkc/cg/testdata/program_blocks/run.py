#!/usr/bin/env python3
"""Run the programs that build and run themselves on every backend and level."""
import argparse
from pathlib import Path
import subprocess

EXPECTED = {
    "self_run_deep": "861\n5151\n",
    "abort_nested": (
        "2: 6 [7, 8, 6]\n"
        "caught deep 6 with [7, 8, 6]\n"
        "5: -1 [7, 8, 6, -1]\n"
        "caught deep 9 with [7, 8, 6, -1]\n"
        "8: -1 [7, 8, 6, -1, -1]\n"
        "index 7 of 2 with [7, 8, 6, -1, -1]\n"
        "6: -2 [7, 8, 6, -1, -1, -2]\n"
        "4: 15 [7, 8, 6, -1, -1, -2, 15]\n"
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", required=True, type=Path)
    parser.add_argument("--honki", type=Path, help="also run honki, the oracle")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    stdlib = str(root / "stdlib")
    runs = [("c", "-O0"), ("c", "-O1"), ("c", "-O2"), ("x64", "-O0"), ("x64", "-O1"), ("x64", "-O2"),
            ("ir", "-O0"), ("ir", "-O1"), ("ir", "-O2")]
    failed = 0
    for name, expected in EXPECTED.items():
        source = str(Path(__file__).with_name(name + ".honk").resolve())
        commands = [(f"{b} {o}", [str(args.honkc.resolve()), "run", o, "--backend", b, "--stdlib", stdlib, source])
                    for b, o in runs]
        if args.honki:
            commands.append(("honki", [str(args.honki.resolve()), "run", "--stdlib", stdlib, source]))
        for what, command in commands:
            result = subprocess.run(command, cwd=root, capture_output=True, text=True, timeout=300)
            passed = result.returncode == 0 and result.stdout == expected
            print(f"{name} {what}: {'PASS' if passed else 'FAIL'}", flush=True)
            if not passed:
                failed += 1
                print(f"status {result.returncode}; stdout {result.stdout!r}")
                print(result.stderr[-2000:])
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
