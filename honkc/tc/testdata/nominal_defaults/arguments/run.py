#!/usr/bin/env python3
"""Check nominal default arguments, inference and captured identity with an already built compiler."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--honkc", type=Path, required=True)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--timeout", type=float, default=60)
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    compiler = args.honkc.resolve()
    here = Path(__file__).resolve().parent
    repo = args.repo.resolve()
    expected = json.loads((here / "expectations.json").read_text())
    sources = {p.name for p in here.glob("*.honk")}
    if not expected or set(expected) != sources:
        parser.error("fixture manifest differs from source set")
    output = args.out.resolve() if args.out else Path(tempfile.mkdtemp(prefix="honk-type-defaults-"))
    if args.out:
        output.mkdir(parents=True, exist_ok=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith("HONKC_")}
    env["HONK_STDLIB"] = str(repo / "stdlib")
    rows = []
    for filename, oracle in expected.items():
        source = here / filename
        command = [str(compiler), "run" if oracle.get("run") else "check", str(source)]
        try:
            result = subprocess.run(command, cwd=repo, env=env, capture_output=True,
                                    text=True, timeout=args.timeout)
            ok = result.returncode == oracle["status"]
            if "stdout" in oracle:
                ok = ok and result.stdout == oracle["stdout"]
            if "diagnostic" in oracle:
                ok = ok and oracle["diagnostic"] in result.stderr
            row = dict(name=filename, command=command, status=result.returncode,
                       stdout=result.stdout, stderr=result.stderr, ok=ok)
        except subprocess.TimeoutExpired:
            row = dict(name=filename, command=command, ok=False, timed_out=True)
        if "parse_status" in oracle:
            parse_command = [str(compiler), "parse", str(source)]
            try:
                parsed = subprocess.run(parse_command, cwd=repo, env=env,
                                        capture_output=True, text=True, timeout=args.timeout)
                parse_ok = parsed.returncode == oracle["parse_status"]
                if "parse_diagnostic" in oracle:
                    parse_ok = parse_ok and oracle["parse_diagnostic"] in parsed.stderr
                row["parse"] = dict(command=parse_command, status=parsed.returncode,
                                    stdout=parsed.stdout, stderr=parsed.stderr, ok=parse_ok)
            except subprocess.TimeoutExpired:
                parse_ok = False
                row["parse"] = dict(command=parse_command, timed_out=True, ok=False)
            row["ok"] = row["ok"] and parse_ok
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
