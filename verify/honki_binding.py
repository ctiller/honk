#!/usr/bin/env python3
"""What of honki the proof modules can see, measured from their imports.

A proof says something about honki only through honki code it imports. This
prints, for the proof modules named on the command line (default
verify/proofs/*.honk): the files under honki/ in their import closure, the
honki names they mention, and how much of honki/run (the interpreter) that
is. verify/proofs/gate.sh fails when verify/ARCHITECTURE.md's copy of this
output (between the honki-binding markers) differs, so the document cannot
claim a binding the imports do not make.
"""

import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMPORT_FROM = re.compile(r'^\s*import\s+([A-Za-z_0-9]+)\s+from\s+"([^"]+)"\s*;', re.M)
IMPORT = re.compile(r'^\s*import\s+(\.?[A-Za-z_0-9.]+)\s*;', re.M)
NAMESPACES = ("honki", "hval", "htok", "hrun", "hchk", "hast", "hlex", "hparse", "hdrive")
NAME = re.compile(r'\b(' + "|".join(NAMESPACES) + r')::([A-Za-z_0-9]+)')


def strip_comments(text):
    return re.sub(r'//[^\n]*', '', text)


def closure(roots):
    """Every file reachable by imports from roots (absolute paths)."""
    seen = {}
    work = [(os.path.abspath(r), os.path.dirname(os.path.abspath(r))) for r in roots]
    while work:
        path, pkg = work.pop()
        if path in seen or not os.path.isfile(path):
            continue
        text = strip_comments(open(path, encoding="utf-8", errors="replace").read())
        seen[path] = text
        here = os.path.dirname(path)
        packages = {}
        for name, d in IMPORT_FROM.findall(text):
            root = os.path.normpath(os.path.join(here, d))
            packages[name] = root
            work.append((os.path.join(root, name + ".honk"), root))
        for spec in IMPORT.findall(text):
            if spec.startswith("."):
                work.append((os.path.join(here, *spec[1:].split(".")) + ".honk", pkg))
                continue
            parts = spec.split(".")
            if parts[0] in packages and len(parts) > 1:
                work.append((os.path.join(packages[parts[0]], *parts[1:]) + ".honk", packages[parts[0]]))
            else:
                work.append((os.path.join(pkg, *parts) + ".honk", pkg))
    return seen


def main():
    proofs = sys.argv[1:] or sorted(glob.glob(os.path.join(ROOT, "verify", "proofs", "*.honk")))
    seen = closure(proofs)
    honki = os.path.join(ROOT, "honki") + os.sep
    files = sorted(os.path.relpath(p, ROOT) for p in seen if p.startswith(honki))
    names = set()
    for p in proofs:
        for ns, n in NAME.findall(strip_comments(open(p, encoding="utf-8", errors="replace").read())):
            names.add(f"{ns}::{n}")
    run_all = sorted(glob.glob(os.path.join(ROOT, "honki", "run", "*.honk")))
    interp = [p for p in run_all if re.search(r'^namespace hrun;', open(p, encoding="utf-8").read(), re.M)]
    interp_seen = [os.path.relpath(p, ROOT) for p in interp if p in seen]
    total = len([f for _, _, fs in os.walk(os.path.join(ROOT, "honki")) for f in fs if f.endswith(".honk")])
    print(f"proof modules: {len(proofs)}")
    print(f"honki files in their import closure: {len(files)} of {total}")
    for f in files:
        print(f"  {f}")
    print(f"honki names they mention: {len(names)}")
    for n in sorted(names):
        print(f"  {n}")
    print(f"interpreter files (namespace hrun) in their import closure: {len(interp_seen)} of {len(interp)}")
    print(f"interpreter names they mention: {len([n for n in names if n.startswith('hrun::')])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
