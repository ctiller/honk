#!/usr/bin/env python3
"""Check handler-lifetime compiler regressions with a built honkc."""
import argparse
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", type=Path, required=True)
    args = parser.parse_args()
    compiler = args.honkc.resolve()
    here = Path(__file__).resolve().parent
    failures = 0
    cases = sorted(here.glob("*.honk"))
    for case in cases:
        reject = case.stem.endswith("_reject")
        if not reject and not case.stem.endswith("_ok"):
            raise ValueError(f"missing expected outcome: {case.name}")
        with tempfile.TemporaryDirectory(prefix="honk-handler-lifetime-") as tmp:
            source = case
            if case.stem == "same_line_installations_ok":
                # Canonical formatting splits the two installation sites.
                # Restore their shared line while retaining distinct columns.
                text = case.read_text()
                assert "//" not in text and text.count("with Own(") == 2
                source = Path(tmp) / case.name
                source.write_text(" ".join(text.splitlines()) + "\n")
            result = subprocess.run([str(compiler), "check", str(source)],
                                    cwd=here.parents[3], capture_output=True,
                                    text=True, timeout=60)
        ok = (result.returncode == 1 and "handler storage" in result.stderr
              if reject else result.returncode == 0)
        print(f"{'PASS' if ok else 'FAIL'} {case.name}")
        if not ok:
            failures += 1
            print(result.stdout + result.stderr)
    print(f"{len(cases)} cases, {failures} failures")
    return int(failures != 0)


if __name__ == "__main__":
    raise SystemExit(main())
