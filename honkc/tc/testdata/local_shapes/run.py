#!/usr/bin/env python3
"""Check locals declared without a type taking the ADT shape their uses need."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', type=Path, required=True)
    parser.add_argument('--repo', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--check-only', action='store_true')
    parser.add_argument('--honki', type=Path, help='also run honki as the oracle of accepted cases')
    parser.add_argument('--timeout', type=float, default=60)
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('--timeout must be positive')
    here = Path(__file__).resolve().parent
    repo = args.repo.resolve() if args.repo else here.parents[3]
    compiler = args.honkc.resolve()
    cases = json.loads((here / 'cases.json').read_text())
    assert {x['file'] for x in cases if not x.get('repository')} == {p.name for p in here.glob('*.honk')}
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}

    def invoke(command):
        try:
            result = subprocess.run(command, cwd=repo, env=env, capture_output=True,
                                    text=True, timeout=args.timeout)
            return dict(command=command, status=result.returncode,
                        stdout=result.stdout, stderr=result.stderr)
        except subprocess.TimeoutExpired:
            return dict(command=command, timed_out=True)

    rows = []
    for case in cases:
        source = (repo if case.get('repository') else here) / case['file']
        parsed = invoke([str(compiler), 'parse', str(source)])
        checked = invoke([str(compiler), 'check', "--stdlib", str(repo / "stdlib"), str(source)])
        ok = parsed.get('status') == 0
        expected_status = 0 if case['expect_ok'] else 1
        ok = ok and checked.get('status') == expected_status
        diagnostic = checked.get('stdout', '') + checked.get('stderr', '')
        ok = ok and all(s in diagnostic for s in case['reject_contains'])
        runtime = []
        if ok and case['expect_ok'] and not args.check_only:
            # Each backend at each level (-O1 and -O2 inline what they can;
            # the cases' recursive callees they cannot).
            for backend in ['c', 'x64', 'ir']:
                for level in ['-O0', '-O1', '-O2']:
                    command = [str(compiler), 'run', '--stdlib', str(repo / 'stdlib'), level]
                    if backend != 'c':
                        command += ['--backend', backend]
                    run = invoke(command + [str(source)])
                    run['backend'] = f'{backend} {level}'
                    run['ok'] = (run.get('status') == 0 and run.get('stdout') == case['stdout']
                                 and not run.get('stderr'))
                    runtime.append(run)
                    ok = ok and run['ok']
        if ok and case['expect_ok'] and args.honki and not case.get('honki_differs'):
            run = invoke([str(args.honki.resolve()), 'run', '--stdlib', str(repo / 'stdlib'), str(source)])
            run['backend'] = 'honki'
            run['ok'] = run.get('status') == 0 and run.get('stdout') == case['stdout']
            runtime.append(run)
            ok = ok and run['ok']
        row = {**case, 'parse': parsed, 'check': checked,
               'status': checked.get('status'), 'stdout': checked.get('stdout', ''),
               'stderr': checked.get('stderr', ''), 'runtime': runtime, 'ok': ok,
               'source_sha256': hashlib.sha256(source.read_bytes()).hexdigest()}
        rows.append(row)
        print(case['file'], 'PASS' if ok else 'FAIL', flush=True)
        (output / 'results.json').write_text(json.dumps(dict(
            compiler=str(compiler),
            compiler_sha256=hashlib.sha256(compiler.read_bytes()).hexdigest(),
            check_only=args.check_only, passed=sum(r['ok'] for r in rows),
            failed=sum(not r['ok'] for r in rows), rows=rows), indent=2) + '\n')
    return int(any(not r['ok'] for r in rows))


if __name__ == '__main__':
    raise SystemExit(main())
