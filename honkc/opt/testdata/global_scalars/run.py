#!/usr/bin/env python3
"""Source outcomes, disable control, exact IR use and corrupted-plan checks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def digest(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def global_loads(text):
    functions = re.findall(r"function %s\d+_main\([^)]*\)[^{]*\{\n(.*?)\n\}", text, re.S)
    assert functions, 'missing actual main IR'
    constants, addresses, loads = {}, {}, []
    for line in functions[-1].splitlines():
        m = re.match(r"\s*(v\d+) = iconst\.i64 (-?\d+)$", line)
        if m:
            constants[m[1]] = int(m[2])
        m = re.match(r"\s*(v\d+) = sym_addr\.i64 %(g\d+_\w+)$", line)
        if m:
            addresses[m[1]] = (m[2], 0)
        m = re.match(r"\s*(v\d+) = iadd (v\d+), (v\d+)$", line)
        if m:
            a, b = m[2], m[3]
            if a in constants and b in addresses:
                a, b = b, a
            if a in addresses and b in constants:
                addresses[m[1]] = (addresses[a][0], addresses[a][1] + constants[b])
        m = re.match(r"\s*(v\d+) = (load|uload64)\.(f32x4|f64x2|(?:f|i)\d+) (v\d+)(?:\+(-?\d+))?$", line)
        if m and m[4] in addresses:
            name, off = addresses[m[4]]
            # Count covered scalar fields even when a later consumer packs
            # their reads. The projection-disable oracle still expects all
            # four source field reads, at their original byte offsets.
            lane = 4 if m[3] == 'f32x4' else 8
            count = ((8 if m[2] == 'uload64' else 16) // lane) if 'x' in m[3] else 1
            for i in range(count):
                loads.append(dict(result=m[1], name=name, offset=off + int(m[5] or 0) + i * lane))
    return loads


def main():
    here = Path(__file__).resolve().parent
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--compiler', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--expect', choices=['before', 'candidate'], default='candidate')
    ap.add_argument('--backends', nargs='+', default=['c', 'ir', 'x64', 'a64'])
    a = ap.parse_args()
    root = here.parents[3]
    a.out.mkdir(exist_ok=False, parents=True)
    matrix = json.loads((here / 'expectations.json').read_text())
    assert set(matrix) == {p.stem for p in (here / 'fixtures').glob('*.honk')}
    rows = []
    env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
    env['HONK_STDLIB'] = str(root / 'stdlib')
    for name, oracle in matrix.items():
        for backend in a.backends:
            modes = ['enabled'] if backend == 'c' or a.expect == 'before' else ['enabled', 'disabled']
            for mode in modes:
                e = env.copy()
                if backend != 'c':
                    e.update(HONKC_OPT_STATS='1', HONKC_IR_DUMP='1', HONKC_OPT_DUMP='1')
                    if mode == 'disabled':
                        e['HONKC_GLOBAL_SCALARS'] = '0'
                    elif a.expect == 'candidate':
                        e['HONKC_GLOBAL_SCALAR_VALIDATION'] = '1'
                source = here / 'fixtures' / (name + '.honk')
                cmd = [str(a.compiler), 'run'] + ([] if backend == 'c' else ['--backend', backend]) + [str(source)]
                stem = name + '-' + backend + '-' + mode
                (a.out / (stem + '.command.json')).write_text(json.dumps(cmd, indent=2) + '\n')
                p = subprocess.run(cmd, cwd=root, env=e, capture_output=True, text=True, timeout=120)
                (a.out / (stem + '.stdout')).write_text(p.stdout)
                (a.out / (stem + '.stderr')).write_text(p.stderr)
                row = dict(case=name, backend=backend, mode=mode, returncode=p.returncode, stdout=p.stdout,
                           source_sha256=digest(source))
                rows.append(row)
                (a.out / 'steps.json').write_text(json.dumps(rows, indent=2) + '\n')
                assert p.returncode == 0 and p.stdout == oracle['stdout'], row
                if backend != 'c':
                    loads = global_loads(p.stderr)
                    row['global_loads'] = loads
                    if a.expect == 'candidate':
                        groups = re.findall(r'^semantic globals: (\d+) validated projections$', p.stderr, re.M)
                        assert len(groups) == 1, stem
                        row['groups'] = int(groups[0])
                        want_zero = mode == 'disabled' or oracle['groups'] == 'zero'
                        assert (row['groups'] == 0) == want_zero, row
                        if mode == 'enabled':
                            report = re.findall(r'^global scalar validation: (\d+) checks, (\d+) failures, (\d+) aliases, (\d+) bindings$', p.stderr, re.M)
                            assert len(report) == 1, stem
                            checks, failed, aliases, bindings = map(int, report[0])
                            row['validation'] = dict(checks=checks, failed=failed, aliases=aliases, bindings=bindings)
                            assert failed == 0 and ((checks == 0) == want_zero), row
                            if not want_zero:
                                assert aliases > 0 and bindings > 0, row
                    if name in ['global_vector', 'elementwise_global']:
                        target = a.expect == 'candidate' and mode == 'enabled'
                        expected_loads = 2 if name == 'global_vector' else 4
                        assert (len(loads) == 0) if target else (len(loads) == expected_loads), row
                    if name == 'local_and_reference':
                        assert any(x['offset'] == 0 for x in loads), 'reference must still read global storage'
                (a.out / 'steps.json').write_text(json.dumps(rows, indent=2) + '\n')
                print('PASS', stem, flush=True)
    result = dict(status='TARGET_MISSING' if a.expect == 'before' else 'PASS',
                  compiler_sha256=digest(a.compiler), outcomes=len(rows), rows=rows)
    (a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    print(result['status'], len(rows), 'outcomes', flush=True)


if __name__ == '__main__':
    main()
