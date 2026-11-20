#!/usr/bin/env python3
"""Check that source and baseline newlines preserve suite accounting."""

import argparse
from itertools import product
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("honki", type=Path)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    binary = args.honki.resolve(strict=True)
    expected = (
        "honki test: 1 passed, 1 known failures (0 not defined yet), "
        "0 unlisted failures, 0 listed but passing"
    )
    header = (
        '---\n'
        'spec: ["docs/design/language/02-lexical-structure.md#2", "docs/design/language/02-lexical-structure.md#2.1"]\n'
        'expect: "ok"\nstdout: ""\n---\n'
    )
    cases = {
        "ok.honk": header + "program main() / {} {}\n",
        # Intentionally wrong oracle: this fixture must be a known failure.
        "known.honk": header + "program main() / {} { let x: i64 = true; }\n",
    }
    with tempfile.TemporaryDirectory(prefix="honk-suite-newlines-") as directory:
        root = Path(directory).resolve()
        assert root.parent == Path(tempfile.gettempdir()).resolve()
        (root / "tests/typing").mkdir(parents=True)
        (root / "tests/baseline").mkdir()
        shutil.copytree(args.root.resolve() / "stdlib", root / "stdlib")
        doc = Path("docs/design/language/02-lexical-structure.md")
        (root / doc).parent.mkdir(parents=True)
        shutil.copyfile(args.root.resolve() / doc, root / doc)
        for bom, source_newline, baseline_newline in product(
            (b"", b"\xef\xbb\xbf"), ("\n", "\r\n"), ("\n", "\r\n")
        ):
            for name, source in cases.items():
                (root / "tests/typing" / name).write_bytes(
                    bom + source.replace("\n", source_newline).encode("utf-8")
                )
            (root / "tests/baseline/honki.txt").write_bytes(
                ("tests/typing/known.honk" + baseline_newline).encode("utf-8")
            )
            result = subprocess.run(
                [str(binary), "test", "--root", str(root)],
                capture_output=True,
                text=True,
                timeout=60,
                check=False,
            )
            label = f"bom={bool(bom)}, source={source_newline!r}, baseline={baseline_newline!r}"
            if result.returncode != 0 or result.stdout.strip() != expected:
                raise AssertionError(
                    f"{label}: exit {result.returncode}\n"
                    f"{result.stdout}{result.stderr}"
                )
            print(f"PASS {label}")


if __name__ == "__main__":
    main()
