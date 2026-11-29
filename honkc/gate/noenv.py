#!/usr/bin/env python3
"""honkc reads no environment variable.

Fails listing every line of honkc's sources (honkc/**/*.honk, the
programs under testdata/ excepted: they are inputs, not honkc) that reads
one through Env::env, env_text or getenv, whatever the variable.

  honkc/gate/noenv.py [--root <repo>]
"""
import argparse, re, sys
from pathlib import Path

READ = re.compile(r"\bEnv::(env|vars|var)\b|\benv_text\s*\(|\bgetenv\b")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    a = ap.parse_args()
    root = Path(a.root)
    hits = []
    for f in sorted((root / "honkc").rglob("*.honk")):
        rel = f.relative_to(root)
        if "testdata" in rel.parts or rel.parts[1] == "gate":
            continue
        for n, line in enumerate(f.read_text(errors="replace").splitlines(), 1):
            code = line.split("//", 1)[0]
            if READ.search(code):
                hits.append(f"{rel}:{n}: {line.strip()[:140]}")
    for h in hits:
        print(f"FAIL env read: {h}")
    print(f"noenv: {len(hits)} environment reads")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main())
