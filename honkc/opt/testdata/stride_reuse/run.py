#!/usr/bin/env python3
"""Check iterator outcomes, active stride coverage, and optional real validator."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    here = Path(__file__).resolve().parent
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', required=True, help='already-built compiler path or PATH name')
    ap.add_argument('--repo-root', type=Path, default=here.parents[3])
    ap.add_argument('--backends', nargs='+', choices=['c', 'ir', 'x64', 'a64'],
                    default=['c', 'ir', 'x64', 'a64'])
    ap.add_argument('--mode', choices=['enabled', 'disabled', 'both'], default='both')
    ap.add_argument('--validation', action='store_true', help='require actual validator corruption checks')
    ap.add_argument('--case', action='append', help='fixture stem; repeat to select cases')
    ap.add_argument('--timeout', type=float, default=180)
    ap.add_argument('--out', type=Path, help='optional JSON results file')
    args = ap.parse_args()
    root = args.repo_root.resolve()
    if args.timeout <= 0 or not (root / 'honkc/main.honk').is_file() or not (root / 'stdlib').is_dir():
        ap.error('positive timeout and a repository with honkc/main.honk and stdlib are required')
    executable = shutil.which(args.honkc)
    if executable is None:
        ap.error('--honkc executable not found')
    compiler = Path(executable).resolve()
    if args.validation and not (root / 'honkc/opt/stride_adversarial.honk').is_file():
        ap.error('--validation requires the real stride_adversarial compiler module')
    manifest = json.loads((here / 'manifest.json').read_text())
    for name, expected_hash in manifest['files'].items():
        if not (here / name).is_file() or sha256(here / name) != expected_hash:
            ap.error('package hash mismatch: ' + name)
    cases = json.loads((here / 'expectations.json').read_text())
    if not cases or len(cases) != manifest['cases'] or set(cases) != {
            p.stem for p in (here / 'fixtures').glob('*.honk')}:
        ap.error('matrix must select every fixture exactly once and must not be empty')
    if args.case and not set(args.case) <= set(cases):
        ap.error('unknown --case')
    cases = {n: e for n, e in cases.items() if not args.case or n in args.case}
    modes = ['enabled', 'disabled'] if args.mode == 'both' else [args.mode]
    base_env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}
    base_env['HONK_STDLIB'] = str(root / 'stdlib')
    rows = []
    for name, oracle in sorted(cases.items()):
        source = here / 'fixtures' / (name + '.honk')
        for backend in dict.fromkeys(args.backends):
            for mode in modes:
                native = backend != 'c'
                wanted = oracle['stride_arms'] if mode == 'enabled' else 0
                env = dict(base_env)
                env['HONKC_OPT_STATS'] = '1'
                if mode == 'disabled':
                    env['HONKC_STRIDE_REUSE'] = '0'
                validation_mode = 'positive' if wanted else 'empty'
                if args.validation and native:
                    env['HONKC_STRIDE_VALIDATION'] = validation_mode
                command = [str(compiler), 'run', '--backend', backend, str(source)]
                row = dict(case=name, backend=backend, mode=mode, command=command,
                           source_sha256=sha256(source), expected_stdout=oracle['stdout'],
                           expected_arms=wanted if native else None)
                try:
                    result = subprocess.run(command, cwd=root, env=env, stdin=subprocess.DEVNULL,
                                            capture_output=True, text=True, errors='replace',
                                            timeout=args.timeout)
                    arms = [int(n) for n in re.findall(
                        r'^semantic stride: (\d+) validated arm plans$', result.stderr, re.MULTILINE)]
                    metadata = [int(n) for n in re.findall(
                        r'^semantic metadata: (\d+) validated groups$', result.stderr, re.MULTILINE)]
                    outcome_ok = result.returncode == oracle['exit'] and result.stdout == oracle['stdout']
                    coverage_ok = not native or arms == [wanted]
                    if native and 'metadata_groups' in oracle:
                        coverage_ok = coverage_ok and metadata == [oracle['metadata_groups']]
                    validator_ok = True
                    counts = []
                    if args.validation and native:
                        marker = 'stride validation: PASS ' + validation_mode
                        validator_ok = (marker in result.stderr.splitlines()
                                        and 'stride validation: FAIL' not in result.stderr)
                        counts = re.findall(r'^stride validation: (\d+) checks, (\d+) failures$',
                                            result.stderr, re.MULTILINE)
                        if wanted:
                            validator_ok = (validator_ok and len(counts) == 1
                                            and int(counts[0][0]) > 0 and int(counts[0][1]) == 0)
                    row.update(ok=bool(outcome_ok and coverage_ok and validator_ok),
                               status=result.returncode, stdout=result.stdout, stderr=result.stderr,
                               actual_arms=arms, actual_metadata=metadata, validator_counts=counts,
                               outcome_ok=outcome_ok, coverage_ok=coverage_ok, validator_ok=validator_ok)
                except subprocess.TimeoutExpired:
                    row.update(ok=False, status=None, error='timeout')
                except OSError as error:
                    row.update(ok=False, status=None, error=str(error))
                rows.append(row)
                print(('PASS ' if row['ok'] else 'FAIL ') + f'{name} {backend} {mode}', flush=True)
                if not row['ok']:
                    print(row.get('stderr', row.get('error', '')), flush=True)
    if not rows:
        ap.error('empty selected suite')
    failed = sum(not row['ok'] for row in rows)
    tracked = ['honkc/opt/stride_check.honk', 'honkc/opt/stride_layout.honk',
               'honkc/opt/stride_adversarial.honk', 'honkc/be/lower/stride.honk']
    report = dict(compiler=str(compiler), compiler_sha256=sha256(compiler), root=str(root),
                  compiler_source_hashes={n: sha256(root / n) for n in tracked if (root / n).is_file()}, rows=rows)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(f'{len(rows)} outcomes, {failed} failures', flush=True)
    return int(failed != 0)


if __name__ == '__main__':
    raise SystemExit(main())
