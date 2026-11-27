#!/usr/bin/env python3
"""Run C-expression sequencing probes against an already-built honkc."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent

def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def trap_kind(stderr):
    messages = re.findall(r'^honk runtime error: ([^\n]*)', stderr, re.MULTILINE)
    if not messages:
        return None, None
    message = messages[0]
    checks = (
        ('overflow', r'^(?:integer )?overflow\b'),
        ('index', r'^index\b'),
        ('slice', r'^slice bounds\b|^slice\b'),
        ('divide', r'^(?:division|divide)(?: by zero| zero|\b)'),
        ('convert', r'^as conversion\b|^(?:integer )?conversion\b|^cannot convert\b|^convert\b'),
    )
    for name, pattern in checks:
        if re.search(pattern, message):
            return name, message
    return 'other', message

def output_text(value):
    # TimeoutExpired may carry bytes even when subprocess.run used text=True.
    if isinstance(value, bytes):
        return value.decode('utf-8', errors='replace')
    return '' if value is None else str(value)

def default_root():
    return next((p for p in HERE.parents if (p / 'stdlib').is_dir()
                 and (p / 'honkc').is_dir()), None)

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', '--compiler', dest='compiler', required=True, help='path to an already-built honkc')
    ap.add_argument('--repo-root', '--root', dest='root', type=Path, default=default_root(),
                    help='source root; defaults to enclosing repository containing stdlib/')
    ap.add_argument('--out', type=Path, required=True, help='new output directory for results.json')
    ap.add_argument('--backends', nargs='+', choices=['c', 'ir', 'x64', 'a64'],
                    default=['c', 'ir', 'x64', 'a64'])
    ap.add_argument('--timeout', type=float, default=90)
    args = ap.parse_args()
    if args.root is None:
        ap.error('cannot infer repository root; supply --repo-root')
    root = args.root.resolve()
    compiler_arg = shutil.which(args.compiler)
    if not compiler_arg:
        ap.error('compiler executable not found')
    compiler = Path(compiler_arg).resolve()
    if not (root / 'stdlib').is_dir() or args.timeout <= 0:
        ap.error('root must contain stdlib/ and timeout must be positive')
    if args.out.exists():
        ap.error('output directory already exists')
    args.out.mkdir(parents=True)
    manifest = json.loads((HERE / 'manifest.json').read_text())
    for name, expected_hash in manifest['files'].items():
        path = HERE / name
        if not path.is_file() or sha256(path) != expected_hash:
            ap.error('package hash mismatch: ' + name)
    matrix = json.loads((HERE / 'expectations.json').read_text())
    if not matrix:
        ap.error('expectations cannot be empty')
    fixture_names = {p.stem for p in (HERE / 'probes').glob('*.honk')}
    if fixture_names != set(matrix):
        ap.error('expectations must cover every probe exactly once')
    env_base = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}
    env_base['HONK_STDLIB'] = str(root / 'stdlib')
    rows = []
    for case, by_backend in matrix.items():
        source = HERE / 'probes' / (case + '.honk')
        for backend in args.backends:
            expected = by_backend[backend]
            command = [str(compiler), 'run', '--backend', backend, str(source)]
            row = dict(case=case, backend=backend, command=command,
                       source_sha256=sha256(source), compiler_sha256=sha256(compiler),
                       expected=expected)
            try:
                p = subprocess.run(command, cwd=root, env=env_base, stdin=subprocess.DEVNULL,
                                   capture_output=True, text=True, errors='replace',
                                   timeout=args.timeout)
                trap, message = trap_kind(p.stderr)
                if 'trap' in expected:
                    ok = p.returncode == 70 and p.stdout == expected.get('stdout', '') and trap == expected['trap']
                else:
                    ok = p.returncode == 0 and p.stdout == expected['stdout'] and trap is None
                row.update(ok=bool(ok), status=p.returncode, stdout=p.stdout, stderr=p.stderr,
                           actual_trap=trap, first_runtime_message=message)
            except subprocess.TimeoutExpired as e:
                row.update(ok=False, status=None, error='timeout',
                           stdout=output_text(e.stdout), stderr=output_text(e.stderr))
            except OSError as e:
                row.update(ok=False, status=None, error=str(e))
            rows.append(row)
            print(case, backend, 'PASS' if row['ok'] else 'FAIL', flush=True)
            (args.out / 'results.json').write_text(json.dumps(rows, indent=2) + '\n')
    raise SystemExit(any(not row['ok'] for row in rows))

if __name__ == '__main__':
    main()
