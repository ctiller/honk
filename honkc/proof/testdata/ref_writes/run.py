#!/usr/bin/env python3
"""Writes and reads through references whose referent the prover does not
know exactly: a call's returned reference, a later name of a multi-value
`.=` binding, a chain through one, a rebound reference.

Each fixture is checked with `honkc check --stdlib <repo>/stdlib`. A fixture
with a `// expect: <text>` line must be rejected (exit 1) with that text in
the output; one with `// status: 0` must be accepted. Zero fixtures fail.
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import sys


def main():
    here = Path(__file__).resolve().parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', required=True)
    parser.add_argument('--repo', type=Path, default=here.parents[3])
    parser.add_argument('--timeout', type=float, default=120)
    args = parser.parse_args()
    compiler = shutil.which(args.honkc)
    if compiler is None:
        parser.error('--honkc executable was not found')
    stdlib = args.repo.resolve() / 'stdlib'
    cases = sorted(here.glob('*.honk'))
    failed = 0
    for case in cases:
        text = case.read_text()
        expects = [l[len('// expect: '):] for l in text.splitlines() if l.startswith('// expect: ')]
        accept = '// status: 0' in text.splitlines()
        if bool(expects) == accept:
            print(f'FAIL {case.name}: needs exactly one of `// expect:` or `// status: 0`')
            failed += 1
            continue
        try:
            r = subprocess.run([compiler, 'check', '--stdlib', str(stdlib), str(case)],
                               stdin=subprocess.DEVNULL, capture_output=True, text=True,
                               timeout=args.timeout)
        except subprocess.TimeoutExpired:
            print(f'FAIL {case.name}: timeout')
            failed += 1
            continue
        out = r.stdout + r.stderr
        if accept:
            ok = r.returncode == 0
        else:
            ok = r.returncode == 1 and all(e in out for e in expects)
        print(('PASS ' if ok else 'FAIL ') + case.name, flush=True)
        if not ok:
            failed += 1
            print(f'  exit {r.returncode}\n' + ''.join('  ' + l + '\n' for l in out.splitlines()))
    if not cases:
        print('FAIL no fixtures')
        failed += 1
    print(f'{len(cases)} cases, {failed} failures')
    return int(failed != 0)


if __name__ == '__main__':
    sys.exit(main())
