#!/usr/bin/env python3
"""Check enum discharge regressions with an already-built native compiler."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess


def main():
    here = Path(__file__).resolve().parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', required=True, help='compiler executable path or PATH name')
    parser.add_argument('--repo-root', type=Path, default=here.parents[3],
                        help='repository root; defaults to the installed script location')
    parser.add_argument('--output', type=Path, help='optional JSON results file')
    parser.add_argument('--timeout', type=float, default=30, help='seconds per check (default:30)')
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('--timeout must be positive')
    root = args.repo_root.resolve()
    if not (root / 'honkc/main.honk').is_file() or not (root / 'stdlib').is_dir():
        parser.error('--repo-root must contain honkc/main.honk and stdlib')
    compiler = shutil.which(args.honkc)
    if compiler is None:
        parser.error('--honkc executable was not found')
    compiler = str(Path(compiler).resolve())
    manifest = json.loads((here / 'manifest.json').read_text())
    for name, wanted in manifest['files'].items():
        path = here / name
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != wanted:
            parser.error('frozen regression file hash mismatch: ' + name)
    matrix = json.loads((here / 'expectations.json').read_text())
    actual_files = {p.name for p in (here / 'fixtures').glob('*.honk')}
    if not matrix or set(matrix) != actual_files or len(matrix) != manifest['cases']:
        parser.error('matrix must select every fixture exactly once and must not be empty')
    env = os.environ.copy()
    env['HONK_STDLIB'] = str(root / 'stdlib')
    rows = []
    for name, case in sorted(matrix.items()):
        expected = case['expected']
        if expected not in ('accept', 'reject') or (expected == 'reject' and not case.get('diagnostic')):
            parser.error('invalid expectation or missing rejection diagnostic: ' + name)
        try:
            result = subprocess.run([compiler, 'check', str(here / 'fixtures' / name)],
                                    cwd=root, env=env, stdin=subprocess.DEVNULL,
                                    capture_output=True, text=True, timeout=args.timeout)
            text = result.stdout + result.stderr
            ok = result.returncode == 0 if expected == 'accept' else (
                result.returncode == 1 and case['diagnostic'] in text)
            row = dict(fixture=name, expected=expected, ok=ok, status=result.returncode,
                       stdout=result.stdout, stderr=result.stderr)
        except subprocess.TimeoutExpired as error:
            row = dict(fixture=name, expected=expected, ok=False, status=None,
                       error='timeout after ' + str(args.timeout) + ' seconds')
        rows.append(row)
        print(('PASS ' if row['ok'] else 'FAIL ') + name, flush=True)
        if not row['ok']:
            print(row.get('stderr', row.get('error', '')) + row.get('stdout', ''), flush=True)
    failed = sum(not row['ok'] for row in rows)
    if args.output:
        args.output.write_text(json.dumps(rows, indent=2) + '\n')
    print(f'{len(rows)} cases, {failed} failures', flush=True)
    return int(failed != 0)


if __name__ == '__main__':
    raise SystemExit(main())
