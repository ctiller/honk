#!/usr/bin/env python3
"""Compare hand-derived ULEB source outcomes across compiler backends."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

EXPECTED = {
    "uleb_boundaries": "0 1 0\n1 2 2\n127 128 2\n128 130 2\n16383 16385 2\n16384 16387 2\n-65 -64 -1 0 1 63 64\n",
    "nested_prefixes": "3 135\n0 1 0 0\n1 2 7 7\n128 130 1 1\n",
    "metadata_rebind": "1 2 7\n128 130 3 3\n0 1\n127 128 9 9\n",
    "checked_roundtrip": "true 128 5 5\nfalse 0\nfalse 0\nfalse 0\ntrue 7 -65 -64 -1 0 1 63 64\n"
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--backends", nargs="+", choices=["c", "ir", "x64", "a64"],
                        default=["c", "ir", "x64", "a64"])
    args = parser.parse_args()
    root, compiler = args.root.resolve(), args.compiler.resolve()
    args.out.mkdir(exist_ok=False, parents=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONKC_")}
    env["HONK_STDLIB"] = str(root / "stdlib")
    rows = []
    for name, oracle in EXPECTED.items():
        source = root / "honkc/be/testdata/lower" / (name + ".honk")
        for backend in args.backends:
            result = subprocess.run(
                [str(compiler), "run", "--backend", backend, str(source)],
                cwd=root, env=env, capture_output=True, text=True, timeout=90)
            ok = result.returncode == 0 and result.stdout == oracle
            rows.append({"case": name, "backend": backend, "ok": ok,
                         "status": result.returncode, "stdout": result.stdout,
                         "stderr": result.stderr,
                         "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest()})
            print(name, backend, "PASS" if ok else "FAIL", flush=True)
            (args.out / "results.json").write_text(json.dumps(rows, indent=2) + "\n")
    failures = sum(not row["ok"] for row in rows)
    print(len(rows), "outcomes", failures, "failures", flush=True)
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
