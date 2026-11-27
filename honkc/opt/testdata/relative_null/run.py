#!/usr/bin/env python3
"""Typed relative-field proof checks using a supplied compiler; Python standard library only.

Requires an already-built semantic candidate compiler. Matching output alone is
insufficient: positive cases MUST expose the checked relational predicate in
pre-optimization IR, which also proves the mandatory forgery audit executed.
"""
import argparse, json, os, re, subprocess
from pathlib import Path

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--honkc', type=Path, required=True)
ap.add_argument('--repo-root', type=Path, default=Path(__file__).resolve().parents[4])
ap.add_argument('--baseline-honkc', type=Path, help='optional same-base compiler for exact trust=none IR comparison')
ap.add_argument('--out', type=Path, required=True)
a = ap.parse_args()
here = Path(__file__).resolve().parent
cases = {
    'direct_field': ('0\n1\n', 'positive'),
    'direct_deref': ('-1\n7\n', 'positive'),
    'widths': ('0\n1\n' * 4, 'positive'),
    'local_link_fallback': ('0\n1\n', 'any'),
    'evaluation_once_fallback': ('0\n1\n2\n', 'any'),
    'pool_fallback': ('0\n1\n', 'positive'),
}
cases.update({
    'pool_rebound': ('7\n11\n13\n2\n1\n', 'positive'),
    'pool_effectful_receiver': ('0\n1\n2\n', 'any'),
    'pool_direct': ('0\n1\n', 'positive'),
    'pool_copied': ('0\n1\n', 'positive'),
    **{f'pool_copied_u{bits}': ('-1\n7\n', 'positive') for bits in (8,16,32,64)},
})
# This pattern is checked in pre-opt IR, not inferred from program output.
pattern = re.compile(
    r'(?P<flag>v\d+) ! range\(0, 0\) (?:proven|fuzz|sorry) = icmp ne v\d+, v\d+\n'
    r'\s*v\d+ = select (?P=flag), v\d+, v\d+')
a.out.mkdir(parents=True, exist_ok=False)
rows = []
for name, (stdout, coverage) in cases.items():
    for mode in ('proven', 'none', 'fact-before', 'fact-after'):
        env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}
        env['HONK_STDLIB'] = str(a.repo_root.resolve() / 'stdlib')
        env['HONKC_IR_DUMP'] = '1'
        env['HONKC_OPT_TRUST'] = 'none' if mode == 'none' else 'proven'
        if mode == 'fact-before': env['HONKC_FACT_CHECK'] = '1'
        if mode == 'fact-after': env['HONKC_FACT_CHECK'] = 'after'
        command = [str(a.honkc.resolve()), 'run', '--backend', 'ir', str(here / (name + '.honk'))]
        p = subprocess.run(command, cwd=a.repo_root, env=env, capture_output=True,
                           text=True, timeout=120)
        count = len(pattern.findall(p.stderr))
        covered = (count > 0 if coverage == 'positive' else True) if mode != 'none' and coverage != 'zero' else count == 0
        ok = p.returncode == 0 and p.stdout == stdout and covered
        row = dict(case=name, mode=mode, status=p.returncode, stdout=p.stdout,
                   expected=stdout, witnesses=count, coverage=coverage, ok=ok, command=command)
        if mode == 'none' and a.baseline_honkc:
            baseline_command = [str(a.baseline_honkc.resolve()), *command[1:]]
            baseline = subprocess.run(baseline_command, cwd=a.repo_root, env=env,
                                      capture_output=True, text=True, timeout=120)
            unchanged = (baseline.returncode == p.returncode and baseline.stdout == p.stdout
                         and baseline.stderr == p.stderr)
            row['baseline_none_ir_unchanged'] = unchanged
            row['ok'] = bool(row['ok'] and unchanged)
            ok = row['ok']
        rows.append(row)
        (a.out / (name + '-' + mode + '.stderr')).write_text(p.stderr)
        print(('PASS' if ok else 'FAIL'), name, mode, 'witnesses=' + str(count), flush=True)
        (a.out / 'results.json').write_text(json.dumps(rows, indent=2) + '\n')
        if not ok:
            raise SystemExit(1)
(a.out / 'results.json').write_text(json.dumps(rows, indent=2) + '\n')
raise SystemExit(0 if rows and all(r['ok'] for r in rows) else 1)
