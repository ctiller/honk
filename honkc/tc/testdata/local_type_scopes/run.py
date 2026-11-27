#!/usr/bin/env python3
"""Check block-local type scopes and nominal declaration identity with an already built compiler."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def materialize_sources(here, output):
    """Keep relative imports beside each source, including parser rejects."""
    copied = output / "sources"

    def ignore(directory, names):
        return [name for name in names
                if name == "__pycache__" or (Path(directory) / name).resolve() == output]

    shutil.copytree(here, copied, ignore=ignore)
    for template in copied.rglob("*.honk.in"):
        template.with_suffix("").write_bytes(template.read_bytes())
    return copied


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--timeout", type=float, default=60)
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    compiler = args.honkc.resolve()
    here = Path(__file__).resolve().parent
    repo = here.parents[3]
    expected = json.loads((here / "expectations.json").read_text())
    sources = {p.name for pattern in ("*.honk", "*.honk.in") for p in here.glob(pattern)}
    if not expected or set(expected) != sources:
        parser.error("fixture manifest differs from source set")
    output = args.out.resolve() if args.out else Path(tempfile.mkdtemp(prefix="honk-local-type-scopes-"))
    if args.out:
        output.mkdir(parents=True, exist_ok=False)
    copied = materialize_sources(here, output)
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONKC_")}
    env["HONK_STDLIB"] = str(repo / "stdlib")
    rows = []
    for filename, oracle in expected.items():
        source = here / filename
        compile_source = copied / (filename[:-3] if filename.endswith(".honk.in") else filename)
        command = [str(compiler), "check", str(compile_source)]
        try:
            result = subprocess.run(command, cwd=repo, env=env, capture_output=True,
                                    text=True, timeout=args.timeout)
            ok = result.returncode == oracle["status"]
            if "diagnostic" in oracle:
                ok = ok and oracle["diagnostic"] in result.stderr
            row = dict(name=filename, command=command, status=result.returncode,
                       stdout=result.stdout, stderr=result.stderr, ok=ok)
        except subprocess.TimeoutExpired:
            row = dict(name=filename, command=command, ok=False, timed_out=True)
        row["source_sha256"] = hashlib.sha256(source.read_bytes()).hexdigest()
        rows.append(row)
        print(f"{'PASS' if row['ok'] else 'FAIL'} {filename}", flush=True)
        if not row["ok"]:
            print(row.get("stdout", "") + row.get("stderr", ""), flush=True)
        (output / "results.json").write_text(json.dumps(dict(
            compiler=str(compiler),
            compiler_sha256=hashlib.sha256(compiler.read_bytes()).hexdigest(),
            rows=rows), indent=2) + "\n")
    print(f"{len(rows)} cases, {sum(not r['ok'] for r in rows)} failures; {output}")
    return int(any(not r["ok"] for r in rows))


if __name__ == "__main__":
    raise SystemExit(main())
