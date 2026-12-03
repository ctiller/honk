#!/usr/bin/env python3
"""Semantic metadata source outcomes and validator witnesses."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def trap_kind(stderr):
    # Inspect the diagnostic itself. Filenames/backtraces may contain words
    # such as overflow_before_index and must never satisfy a trap oracle.
    messages = re.findall(r'^honk runtime error: ([^\n]*)', stderr, re.MULTILINE)
    if not messages:
        return None
    message = messages[0]
    if re.match(r'^(?:integer )?overflow\b', message):
        return 'overflow'
    if re.match(r'^index\b', message):
        return 'index'
    return 'other'


def main():
    here = Path(__file__).resolve().parent
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', required=True, help='already-built compiler path or PATH name')
    ap.add_argument('--repo-root', type=Path, default=here.parents[3])
    ap.add_argument('--backends', nargs='+', choices=['c', 'ir', 'x64', 'a64'],
                    default=['ir', 'x64', 'a64'])
    ap.add_argument('--suite', choices=['sources', 'validator', 'all'], default='all')
    ap.add_argument('--case', action='append', help='fixture stem; repeat to select cases')
    ap.add_argument('--timeout', type=float, default=120)
    ap.add_argument('--out', type=Path, help='optional JSON report')
    args = ap.parse_args()
    root = args.repo_root.resolve()
    if args.timeout <= 0 or not (root / 'honkc/main.honk').is_file():
        ap.error('positive timeout and a repository containing honkc/main.honk are required')
    found = shutil.which(args.honkc)
    if found is None:
        ap.error('--honkc executable not found')
    compiler = Path(found).resolve()
    manifest = json.loads((here / 'manifest.json').read_text())
    for name, wanted in manifest['files'].items():
        if not (here / name).is_file() or digest(here / name) != wanted:
            ap.error('package hash mismatch: ' + name)
    matrix = json.loads((here / 'expectations.json').read_text())
    if not matrix or set(matrix) != {p.stem for p in (here / 'fixtures').glob('*.honk')}:
        ap.error('matrix must select every fixture exactly once and must not be empty')
    if args.case and not set(args.case) <= set(matrix):
        ap.error('unknown --case')
    selected = {n: e for n, e in matrix.items() if not args.case or n in args.case}
    if args.suite != 'sources' and not (root / 'honkc/opt/metadata_adversarial.honk').is_file():
        ap.error('validator suite requires the real metadata_adversarial compiler module')
    rows = []

    def execute(name, expected, backend, validator=None):
        mode = 'enabled'
        source = here / 'fixtures' / (name + '.honk')
        command = [str(compiler), 'run', '-O1', '--trust=unverified', '--stdlib', str(root / 'stdlib'), '--opt-stats',
                   '--backend', backend, str(source)]
        row = dict(case=name, backend=backend, mode=mode, validator=validator,
                   command=command, source_sha256=digest(source))
        try:
            p = subprocess.run(command, cwd=root, stdin=subprocess.DEVNULL,
                               capture_output=True, text=True, errors='replace', timeout=args.timeout)
            groups = [int(n) for n in re.findall(
                r'^semantic metadata: (\d+) validated groups$', p.stderr, re.MULTILINE)]
            trap = trap_kind(p.stderr)
            outcomes = p.returncode == expected['exit'] and p.stdout == expected['stdout']
            if expected.get('trap'):
                outcomes = outcomes and trap == expected['trap']
            elif trap is not None:
                outcomes = False
            coverage = True
            if backend != 'c':
                coverage = len(groups) == 1
                if coverage:
                    goal = expected['groups']
                    coverage = groups[0] == 0 if goal == 'zero' else (
                        groups[0] > 0 if goal == 'positive' else True)
            # The validators run in every native lowering; a failure fails the run.
            marker = True
            if validator in ('mutate', 'fields', 'cross'):
                part = {'mutate': 'plans', 'fields': 'fields', 'cross': 'cross'}[validator]
                marker = marker and bool(re.search(
                    r'^metadata validation: .*\b' + part + r' PASS\b', p.stderr, re.MULTILINE))
                marker = marker and bool(groups) and groups[0] > 0
            elif validator == 'empty':
                marker = marker and groups == [0]
            ok = bool(outcomes and coverage and marker)
            known = expected.get('known_baseline_mismatch', {})
            known_mismatch = (not outcomes and backend == known.get('backend')
                              and trap == known.get('actual_trap'))
            row.update(ok=ok, status=p.returncode, stdout=p.stdout, stderr=p.stderr,
                       actual_trap=trap, groups=groups, outcome_ok=bool(outcomes),
                       coverage_ok=bool(coverage), validator_ok=bool(marker),
                       known_baseline_mismatch=bool(known_mismatch))
        except subprocess.TimeoutExpired:
            row.update(ok=False, status=None, error='timeout')
        except OSError as error:
            row.update(ok=False, status=None, error=str(error))
        rows.append(row)
        label = 'PASS' if row['ok'] else 'KNOWN-BASELINE-FAIL' if row.get('known_baseline_mismatch') else 'FAIL'
        print(f'{label} {name} {backend} {mode}' + (f' validator={validator}' if validator else ''), flush=True)
        if not row['ok']:
            print(row.get('stderr', row.get('error', '')), flush=True)

    if args.suite != 'validator':
        for name, expected in sorted(selected.items()):
            for backend in dict.fromkeys(args.backends):
                execute(name, expected, backend)
    if args.suite != 'sources':
        for name, expected in sorted(selected.items()):
            if expected.get('validator'):
                execute(name, expected, 'ir', expected['validator'])
    if not rows:
        ap.error('selected suite has no cases')
    failed = sum(not r['ok'] for r in rows)
    tracked = ['honkc/opt/metadata_make.honk', 'honkc/opt/metadata_check.honk',
               'honkc/opt/metadata_adversarial.honk', 'honkc/be/lower/metadata.honk']
    sources = {name: digest(root / name) for name in tracked if (root / name).is_file()}
    report = dict(compiler=str(compiler), compiler_sha256=digest(compiler), root=str(root),
                  compiler_source_hashes=sources, rows=rows)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(f'{len(rows)} outcomes, {failed} failures', flush=True)
    return int(failed != 0)


if __name__ == '__main__':
    raise SystemExit(main())
