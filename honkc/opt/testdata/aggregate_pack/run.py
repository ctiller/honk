#!/usr/bin/env python3
"""Packed source outcomes, scalar controls and proof corruption checks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def main():
    here = Path(__file__).resolve().parent
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--compiler', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--expect', choices=['before', 'candidate'], default='candidate')
    a = ap.parse_args()
    a.out.mkdir(exist_ok=False, parents=True)
    root = here.parents[3]
    env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
    env['HONK_STDLIB'] = str(root / 'stdlib')
    fixtures = [(p, 'PASS\n', p.stem != 'fallback') for p in sorted((here / 'fixtures').glob('*.honk'))]
    fixtures.append((here.parent / 'global_scalars/fixtures/elementwise_global.honk', '26\ntrue\n', True))
    rows = []
    for source, expected, eligible in fixtures:
        for backend in ['c', 'ir', 'a64', 'x64']:
            modes = ['enabled', 'disabled'] if backend == 'x64' and a.expect == 'candidate' else ['enabled']
            for mode in modes:
                e = env.copy()
                if backend != 'c':
                    e.update(HONKC_OPT_STATS='1', HONKC_IR_DUMP='1', HONKC_OPT_DUMP='1')
                    if a.expect == 'candidate':
                        e['HONKC_AGGREGATE_PACK_VALIDATION'] = '1'
                if mode == 'disabled':
                    e['HONKC_AGGREGATE_PACK'] = '0'
                cmd = [str(a.compiler), 'run'] + ([] if backend == 'c' else ['--backend', backend]) + [str(source)]
                stem = source.stem + '-' + backend + '-' + mode
                (a.out / (stem + '.command.json')).write_text(json.dumps(cmd, indent=2) + '\n')
                p = subprocess.run(cmd, cwd=root, env=e, capture_output=True, text=True, timeout=120)
                (a.out / (stem + '.stdout')).write_text(p.stdout)
                (a.out / (stem + '.stderr')).write_text(p.stderr)
                row = dict(case=source.stem, backend=backend, mode=mode, status=p.returncode,
                           stdout=p.stdout, source_sha256=hashlib.sha256(source.read_bytes()).hexdigest())
                rows.append(row)
                (a.out / 'steps.json').write_text(json.dumps(rows, indent=2) + '\n')
                assert p.returncode == 0 and p.stdout == expected, row
                target = eligible and backend == 'x64' and mode == 'enabled' and a.expect == 'candidate'
                vectors = len(re.findall(r'\b(?:f32x4|f64x2)\b', p.stderr))
                row['vector_mentions'] = vectors
                assert (vectors > 0) == target, row
                if backend != 'c' and a.expect == 'candidate':
                    groups = re.findall(r'^semantic aggregate packs: (\d+) validated operations$', p.stderr, re.M)
                    assert len(groups) == 1 and (int(groups[0]) > 0) == target, row
                    report = re.findall(r'^aggregate pack validation: (\d+) checks, (\d+) failures, (\d+) bindings, (\d+) stale$', p.stderr, re.M)
                    assert len(report) == 1, row
                    checks, failed, bindings, stale = map(int, report[0])
                    row['proof_checks'] = dict(checks=checks, failed=failed, bindings=bindings, stale=stale)
                    assert failed == 0 and (checks > 0) == target and (stale > 0) == target, row
                    if target and source.stem in ['shapes', 'effects', 'precision']:
                        assert bindings > 0, row
                (a.out / 'steps.json').write_text(json.dumps(rows, indent=2) + '\n')
                print('PASS', stem, flush=True)
    result = dict(status='PACKING_MISSING' if a.expect == 'before' else 'PASS', outcomes=len(rows),
                  compiler_sha256=hashlib.sha256(a.compiler.read_bytes()).hexdigest(), rows=rows)
    (a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    print(result['status'], len(rows), 'outcomes', flush=True)


if __name__ == '__main__':
    main()
